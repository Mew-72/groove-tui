use anyhow::{bail, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use eframe::egui;
use rustypipe::client::RustyPipe;
use rustypipe::model::VideoItem;
use std::io::{Cursor, ErrorKind};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex, OnceLock,
};
use std::{thread, time::Duration};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

// How many results a search returns.
const SEARCH_RESULT_COUNT: usize = 8;
// googlevideo serves audio in ranged chunks; 4 MB keeps progress updates frequent.
const DOWNLOAD_CHUNK: u64 = 4 * 1024 * 1024;

type SharedStatus = Arc<Mutex<String>>;

fn set_status(status: &SharedStatus, message: impl Into<String>) {
    if let Ok(mut current) = status.lock() {
        *current = message.into();
    }
}

#[derive(Clone, Debug)]
struct Track {
    id: String,
    title: String,
    channel: String,
    duration_secs: Option<u32>,
    /// true for results from regular YouTube search, false for YouTube Music songs
    from_youtube: bool,
}

impl Track {
    fn duration_label(&self) -> String {
        match self.duration_secs {
            Some(total) => format!("{}:{:02}", total / 60, total % 60),
            None => "--:--".to_owned(),
        }
    }
}

struct MusicTestApp {
    query: String,
    status: SharedStatus,
    results: Arc<Mutex<Vec<Track>>>,
    now_playing: Arc<Mutex<Option<Track>>>,
    searching: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Default for MusicTestApp {
    fn default() -> Self {
        Self {
            query: String::new(),
            status: Arc::new(Mutex::new("Type a song name and press Search.".to_owned())),
            results: Arc::new(Mutex::new(Vec::new())),
            now_playing: Arc::new(Mutex::new(None)),
            searching: Arc::new(AtomicBool::new(false)),
            running: Arc::new(AtomicBool::new(false)),
            stop: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl MusicTestApp {
    fn start_search(&self) {
        let query = self.query.trim().to_owned();
        if query.is_empty() || self.searching.swap(true, Ordering::AcqRel) {
            return;
        }
        let status = Arc::clone(&self.status);
        let results = Arc::clone(&self.results);
        let searching = Arc::clone(&self.searching);
        set_status(&status, format!("Searching for “{query}”…"));

        thread::spawn(move || {
            match search_tracks(&query) {
                Ok(found) if found.is_empty() => {
                    set_status(&status, "No results.");
                    if let Ok(mut list) = results.lock() {
                        list.clear();
                    }
                }
                Ok(found) => {
                    let videos = found.iter().filter(|track| track.from_youtube).count();
                    set_status(
                        &status,
                        format!(
                            "Found {} songs and {} YouTube videos. Click one to play.",
                            found.len() - videos,
                            videos
                        ),
                    );
                    if let Ok(mut list) = results.lock() {
                        *list = found;
                    }
                }
                Err(error) => set_status(&status, format!("Search failed: {error:#}")),
            }
            searching.store(false, Ordering::Release);
        });
    }

    fn start_playback(&self, track: Track) {
        if self.running.swap(true, Ordering::AcqRel) {
            return;
        }
        self.stop.store(false, Ordering::Release);
        if let Ok(mut current) = self.now_playing.lock() {
            *current = Some(track.clone());
        }

        let status = Arc::clone(&self.status);
        let running = Arc::clone(&self.running);
        let stop = Arc::clone(&self.stop);
        thread::spawn(move || {
            if let Err(error) = play_track(&track, &status, &stop) {
                set_status(&status, format!("Error: {error:#}"));
            }
            running.store(false, Ordering::Release);
        });
    }
}

impl eframe::App for MusicTestApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(egui::Visuals::dark());
        let status_text = self
            .status
            .lock()
            .map(|value| value.clone())
            .unwrap_or_else(|_| "Status unavailable".to_owned());
        let results = self.results.lock().map(|list| list.clone()).unwrap_or_default();
        let now_playing = self.now_playing.lock().ok().and_then(|current| current.clone());
        let is_running = self.running.load(Ordering::Relaxed);
        let is_searching = self.searching.load(Ordering::Relaxed);

        let mut search_requested = false;
        let mut track_to_play: Option<Track> = None;
        let mut stop_requested = false;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(egui::Color32::from_rgb(15, 17, 24))
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("RUST AUDIO LAB")
                        .size(12.0)
                        .strong()
                        .color(egui::Color32::from_rgb(145, 155, 180)),
                );
                ui.add_space(10.0);

                // Search row
                ui.horizontal(|ui| {
                    let search_box = ui.add_sized(
                        [ui.available_width() - 100.0, 32.0],
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text("Search for a song or artist…"),
                    );
                    let enter_pressed =
                        search_box.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    let search_button = egui::Button::new(
                        egui::RichText::new(if is_searching { "Searching…" } else { "Search" }).strong(),
                    )
                    .fill(egui::Color32::from_rgb(124, 92, 255))
                    .min_size(egui::vec2(90.0, 32.0));
                    if (ui.add_enabled(!is_searching, search_button).clicked() || enter_pressed)
                        && !is_searching
                    {
                        search_requested = true;
                    }
                });

                ui.add_space(12.0);

                // Now playing + stop
                ui.horizontal(|ui| {
                    if let (Some(track), true) = (&now_playing, is_running) {
                        ui.label(
                            egui::RichText::new(format!("♪ {}", track.title))
                                .size(14.0)
                                .strong()
                                .color(egui::Color32::WHITE),
                        );
                        if ui.button("■ Stop").clicked() {
                            stop_requested = true;
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("Nothing playing")
                                .size(14.0)
                                .color(egui::Color32::from_rgb(120, 128, 148)),
                        );
                    }
                });

                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(status_text)
                        .size(12.0)
                        .color(egui::Color32::from_rgb(175, 181, 198)),
                );
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                // Results
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let mut last_section: Option<bool> = None;
                    for track in &results {
                        if last_section != Some(track.from_youtube) {
                            last_section = Some(track.from_youtube);
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(if track.from_youtube {
                                    "MORE FROM YOUTUBE"
                                } else {
                                    "SONGS · YOUTUBE MUSIC"
                                })
                                .size(11.0)
                                .strong()
                                .color(egui::Color32::from_rgb(145, 155, 180)),
                            );
                            ui.add_space(2.0);
                        }
                        let details = if track.channel.is_empty() {
                            track.duration_label()
                        } else {
                            format!("{}  ·  {}", track.channel, track.duration_label())
                        };
                        let label = format!("{}\n{}", track.title, details);
                        let row = egui::Button::new(egui::RichText::new(label).size(13.0))
                            .min_size(egui::vec2(ui.available_width(), 44.0))
                            .fill(egui::Color32::from_rgb(27, 30, 42));
                        if ui.add_enabled(!is_running, row).clicked() {
                            track_to_play = Some(track.clone());
                        }
                    }
                });
            });

        if search_requested {
            self.start_search();
        }
        if stop_requested {
            self.stop.store(true, Ordering::Release);
            set_status(&self.status, "Stopping…");
        }
        if let Some(track) = track_to_play {
            self.start_playback(track);
        }

        // Refresh the status label while worker threads are doing network/audio work.
        ctx.request_repaint_after(Duration::from_millis(200));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([640.0, 560.0])
            .with_min_inner_size([480.0, 400.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Rust Audio Lab",
        options,
        Box::new(|_creation_context| Ok(Box::new(MusicTestApp::default()))),
    )
}

// ---------------------------------------------------------------------------
// yt-dlp integration: used only for searching and for resolving a stream URL.
// Downloading, decoding and playback are done by this program.
// ---------------------------------------------------------------------------

/// Folder that contains `yt-dlp.exe` (and `deno.exe`, which yt-dlp needs for YouTube's
/// signature scripts). Looks at `./tools`, next to the exe, and the project root of a cargo build.
fn tools_dir() -> Option<PathBuf> {
    let mut candidates = vec![PathBuf::from("tools")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("tools"));
            candidates.push(dir.join("..").join("..").join("tools"));
        }
    }
    candidates
        .into_iter()
        .find(|dir| dir.join("yt-dlp.exe").is_file())
        .and_then(|dir| dir.canonicalize().ok())
}

/// Builds a yt-dlp command (bundled copy if present, otherwise whatever is on PATH).
fn ytdlp_command() -> Command {
    let tools = tools_dir();
    let mut command = match &tools {
        Some(dir) => Command::new(dir.join("yt-dlp.exe")),
        None => Command::new("yt-dlp"),
    };

    // Make the bundled Deno visible to yt-dlp.
    if let Some(dir) = &tools {
        let mut paths = vec![dir.clone()];
        if let Some(existing) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            command.env("PATH", joined);
        }
    }

    command.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash
    }
    command
}

/// Runs a prepared yt-dlp command and returns stdout, or a readable error from stderr.
fn run_ytdlp(mut command: Command, what: &str) -> Result<String> {
    let output = command.output().with_context(|| {
        format!("Could not start yt-dlp for {what}. Put yt-dlp.exe and deno.exe in the `tools` folder.")
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("unknown error");
        bail!("yt-dlp failed during {what}: {detail}");
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Searches YouTube Music songs and regular YouTube videos at the same time with RustyPipe.
/// Songs come first. Videos whose id is already in the song list are dropped, so tracks that
/// exist only on YouTube (official audio uploads, lyric videos, ...) still show up below.
fn search_tracks(query: &str) -> Result<Vec<Track>> {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    static RUSTYPIPE: OnceLock<RustyPipe> = OnceLock::new();

    let runtime = RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("could not create the Tokio runtime")
    });
    let rustypipe = RUSTYPIPE.get_or_init(RustyPipe::new);

    let music_query = rustypipe.query();
    let video_query = rustypipe.query();
    let (songs, videos) = runtime.block_on(async {
        tokio::join!(
            music_query.music_search_tracks(query),
            video_query.search::<VideoItem, _>(query)
        )
    });

    let mut tracks = Vec::new();
    let mut errors = Vec::new();

    match songs {
        Ok(result) => {
            for song in result.items.items.into_iter().take(SEARCH_RESULT_COUNT) {
                tracks.push(Track {
                    id: song.id,
                    title: song.name,
                    channel: song
                        .artists
                        .iter()
                        .map(|artist| artist.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    duration_secs: song.duration,
                    from_youtube: false,
                });
            }
        }
        Err(error) => errors.push(format!("YouTube Music search: {error}")),
    }

    match videos {
        Ok(result) => {
            let song_count = tracks.len();
            for video in result.items.items.into_iter().take(SEARCH_RESULT_COUNT) {
                if tracks[..song_count].iter().any(|song| song.id == video.id) {
                    continue;
                }
                tracks.push(Track {
                    id: video.id,
                    title: video.name,
                    channel: video.channel.map(|channel| channel.name).unwrap_or_default(),
                    duration_secs: video.duration,
                    from_youtube: true,
                });
            }
        }
        Err(error) => errors.push(format!("YouTube search: {error}")),
    }

    if tracks.is_empty() && !errors.is_empty() {
        bail!("{}", errors.join("; "));
    }
    Ok(tracks)
}

/// Where yt-dlp should take YouTube cookies from (used when YouTube asks "confirm you're not a bot").
#[derive(Clone, Debug)]
enum CookieSource {
    None,
    File(PathBuf),
    Browser(&'static str),
}

/// Cookie sources to try, in order: no cookies (or `tools/cookies.txt` if present), then any
/// installed browsers. Firefox first: Chrome-family browsers often cannot be read on Windows.
fn cookie_sources() -> Vec<CookieSource> {
    let mut sources = Vec::new();

    match tools_dir().map(|dir| dir.join("cookies.txt")).filter(|path| path.is_file()) {
        Some(path) => sources.push(CookieSource::File(path)),
        None => sources.push(CookieSource::None),
    }

    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    let browsers: [(&'static str, Option<PathBuf>); 4] = [
        ("firefox", roaming.map(|dir| dir.join("Mozilla").join("Firefox").join("Profiles"))),
        ("edge", local.clone().map(|dir| dir.join("Microsoft").join("Edge").join("User Data"))),
        ("chrome", local.clone().map(|dir| dir.join("Google").join("Chrome").join("User Data"))),
        ("brave", local.map(|dir| dir.join("BraveSoftware").join("Brave-Browser").join("User Data"))),
    ];
    for (name, dir) in browsers {
        if dir.map(|dir| dir.is_dir()).unwrap_or(false) {
            sources.push(CookieSource::Browser(name));
        }
    }
    sources
}

/// Asks yt-dlp for the direct (signed) audio URL. No audio is downloaded by yt-dlp.
fn resolve_stream_url(video_id: &str) -> Result<String> {
    let mut failures: Vec<String> = Vec::new();

    for source in cookie_sources() {
        let mut command = ytdlp_command();
        command
            .args(["-g", "-f", "140/bestaudio[ext=m4a]/bestaudio"])
            .args(["--no-playlist", "--no-warnings", "--socket-timeout", "10"]);
        match &source {
            CookieSource::None => {}
            CookieSource::File(path) => {
                command.arg("--cookies").arg(path);
            }
            CookieSource::Browser(name) => {
                command.arg("--cookies-from-browser").arg(name);
            }
        }
        command.arg(format!("https://www.youtube.com/watch?v={video_id}"));

        match run_ytdlp(command, "stream URL lookup") {
            Ok(stdout) => {
                if let Some(url) = stdout.lines().map(str::trim).find(|line| line.starts_with("http")) {
                    return Ok(url.to_owned());
                }
                failures.push(format!("{source:?}: yt-dlp returned no URL"));
            }
            Err(error) => {
                let message = format!("{error:#}");
                // Only a bot check or unreadable cookies are worth retrying with other cookies.
                let retryable = message.contains("Sign in to confirm")
                    || message.contains("cookie")
                    || message.contains("DPAPI");
                failures.push(format!("{source:?}: {message}"));
                if !retryable {
                    break;
                }
            }
        }
    }

    let bot_check = failures.iter().any(|failure| failure.contains("Sign in to confirm"));
    let summary = failures.join("\n");
    if bot_check {
        bail!(
            "YouTube is asking for sign-in (bot check). Close your browser and retry, or export your YouTube cookies to `tools/cookies.txt`.\n{summary}"
        );
    }
    bail!("Could not get a stream URL.\n{summary}")
}

/// File-extension hint for Symphonia, taken from the `mime=` parameter of the stream URL.
fn extension_from_url(url: &str) -> &'static str {
    if url.contains("mime=audio%2Fwebm") {
        "webm"
    } else {
        "m4a"
    }
}

/// Downloads the stream into memory using ranged requests (googlevideo rejects huge plain GETs).
fn download_stream(url: &str, status: &SharedStatus, stop: &AtomicBool) -> Result<Vec<u8>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("Could not create the Tokio runtime")?;

    runtime.block_on(async {
        let http = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/124.0.0.0 Safari/537.36")
            .build()
            .context("Could not create the HTTP client")?;

        let mut data = Vec::<u8>::new();
        let mut total: Option<u64> = None;

        loop {
            if stop.load(Ordering::Acquire) {
                bail!("Stopped.");
            }
            let start = data.len() as u64;
            let end = start + DOWNLOAD_CHUNK - 1;
            let response = http
                .get(url)
                .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
                .header(reqwest::header::REFERER, "https://www.youtube.com/")
                .send()
                .await
                .context("HTTP request for the audio stream failed")?
                .error_for_status()
                .context("The audio server rejected the request")?;

            // `Content-Range: bytes 0-4194303/9876543` tells us the full size.
            if total.is_none() {
                total = response
                    .headers()
                    .get(reqwest::header::CONTENT_RANGE)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.rsplit('/').next())
                    .and_then(|value| value.trim().parse::<u64>().ok());
            }

            let chunk = response.bytes().await.context("Could not read the audio response body")?;
            if chunk.is_empty() {
                break;
            }
            data.extend_from_slice(&chunk);

            match total {
                Some(total) => {
                    set_status(
                        status,
                        format!(
                            "Downloading… {:.1} / {:.1} MB",
                            data.len() as f64 / 1_048_576.0,
                            total as f64 / 1_048_576.0
                        ),
                    );
                    if data.len() as u64 >= total {
                        break;
                    }
                }
                None => break, // server ignored Range and sent everything in one go
            }
        }
        Ok(data)
    })
}

/// Makes a video title safe to use as a Windows file name.
fn sanitize_file_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim();
    let limited: String = trimmed.chars().take(120).collect();
    if limited.is_empty() { "audio".to_owned() } else { limited }
}

fn play_track(track: &Track, status: &SharedStatus, stop: &AtomicBool) -> Result<()> {
    set_status(status, "Resolving stream URL with yt-dlp…");
    let url = resolve_stream_url(&track.id)?;
    if stop.load(Ordering::Acquire) {
        set_status(status, "Stopped.");
        return Ok(());
    }

    let extension = extension_from_url(&url);
    let audio_bytes = match download_stream(&url, status, stop) {
        Ok(bytes) => bytes,
        Err(_) if stop.load(Ordering::Acquire) => {
            set_status(status, "Stopped.");
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    if audio_bytes.is_empty() {
        bail!("The audio URL returned an empty response.");
    }

    // Keep a copy of the downloaded audio in the current directory. The bytes are saved
    // exactly as received (AAC in an .m4a container, or Opus in .webm), so the extension
    // matches the real format. A failure here must not stop playback.
    let saved_name = format!("{}.{}", sanitize_file_name(&track.title), extension);
    if let Err(error) = std::fs::write(&saved_name, &audio_bytes) {
        eprintln!("Could not save {saved_name}: {error}");
    }

    set_status(
        status,
        format!("Downloaded {:.1} MB. Decoding…", audio_bytes.len() as f64 / 1_048_576.0),
    );
    let (decoded_samples, source_rate, source_channels) = decode_audio(audio_bytes, extension)?;
    if stop.load(Ordering::Acquire) {
        set_status(status, "Stopped.");
        return Ok(());
    }

    play_pcm(decoded_samples, source_rate, source_channels, status, stop)?;
    set_status(
        status,
        if stop.load(Ordering::Acquire) { "Stopped." } else { "Playback finished." },
    );
    Ok(())
}

fn decode_audio(bytes: Vec<u8>, extension: &str) -> Result<(Vec<f32>, u32, usize)> {
    let source = Cursor::new(bytes);
    let media_stream = MediaSourceStream::new(Box::new(source), Default::default());

    let mut hint = Hint::new();
    if !extension.is_empty() {
        hint.with_extension(extension);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            media_stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .context("Symphonia could not identify/de-mux the downloaded audio format")?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .context("No default audio track was found")?;
    let track_id = track.id;
    let codec_params = track.codec_params.clone();
    let _ = track;

    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .context("Symphonia does not support this audio codec")?;

    let mut samples = Vec::<f32>::new();
    let mut sample_buffer: Option<SampleBuffer<f32>> = None;
    let mut source_rate: Option<u32> = None;
    let mut source_channels: Option<usize> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                bail!("Symphonia requested a decoder reset; this simple test does not handle chained streams.");
            }
            Err(error) => return Err(error).context("Error while reading an audio packet"),
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                if sample_buffer.is_none() {
                    source_rate = Some(decoded.spec().rate);
                    source_channels = Some(decoded.spec().channels.count());
                    sample_buffer = Some(SampleBuffer::<f32>::new(
                        decoded.capacity() as u64,
                        *decoded.spec(),
                    ));
                }

                let output = sample_buffer
                    .as_mut()
                    .expect("sample buffer was initialized above");
                output.copy_interleaved_ref(decoded);
                samples.extend_from_slice(output.samples());
            }
            Err(SymphoniaError::DecodeError(_)) => {
                // A damaged packet can be skipped; keep trying the remaining packets.
                continue;
            }
            Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                break;
            }
            Err(error) => return Err(error).context("Symphonia failed to decode an audio packet"),
        }
    }

    if samples.is_empty() {
        bail!("Symphonia decoded zero audio samples.");
    }

    Ok((
        samples,
        source_rate.context("Could not determine the decoded sample rate")?,
        source_channels.context("Could not determine the decoded channel count")?,
    ))
}

fn play_pcm(
    source_samples: Vec<f32>,
    source_rate: u32,
    source_channels: usize,
    status: &SharedStatus,
    stop: &AtomicBool,
) -> Result<()> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .context("No default audio output device was found")?;
    let supported_config = device
        .default_output_config()
        .context("Could not query the default audio output configuration")?;
    let sample_format = supported_config.sample_format();
    let config: cpal::StreamConfig = supported_config.into();
    let output_rate = config.sample_rate.0;
    let output_channels = config.channels as usize;

    let stereo_samples = Arc::new(resample_to_stereo(
        &source_samples,
        source_rate,
        source_channels,
        output_rate,
    ));
    if stereo_samples.is_empty() {
        bail!("No samples remained after converting to the output sample rate.");
    }

    let cursor = Arc::new(AtomicUsize::new(0));
    let stream = match sample_format {
        cpal::SampleFormat::F32 => {
            let audio = Arc::clone(&stereo_samples);
            let position = Arc::clone(&cursor);
            device.build_output_stream(
                &config,
                move |output: &mut [f32], _| {
                    render_samples(output, &audio, &position, output_channels, |v| v);
                },
                |error| eprintln!("CPAL output error: {error}"),
                None,
            )?
        }
        cpal::SampleFormat::I16 => {
            let audio = Arc::clone(&stereo_samples);
            let position = Arc::clone(&cursor);
            device.build_output_stream(
                &config,
                move |output: &mut [i16], _| {
                    render_samples(output, &audio, &position, output_channels, |v| {
                        (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
                    });
                },
                |error| eprintln!("CPAL output error: {error}"),
                None,
            )?
        }
        cpal::SampleFormat::U16 => {
            let audio = Arc::clone(&stereo_samples);
            let position = Arc::clone(&cursor);
            device.build_output_stream(
                &config,
                move |output: &mut [u16], _| {
                    render_samples(output, &audio, &position, output_channels, |v| {
                        (((v.clamp(-1.0, 1.0) + 1.0) * 0.5) * u16::MAX as f32) as u16
                    });
                },
                |error| eprintln!("CPAL output error: {error}"),
                None,
            )?
        }
        other => bail!("Unsupported default audio sample format: {other:?}"),
    };

    stream.play().context("Could not start the audio output stream")?;
    set_status(
        status,
        format!(
            "Playing via CPAL at {} Hz / {} output channel(s)…",
            output_rate, output_channels
        ),
    );

    // Keep the CPAL stream alive until the callback has consumed the decoded audio.
    while cursor.load(Ordering::Relaxed) < stereo_samples.len() && !stop.load(Ordering::Acquire) {
        thread::sleep(Duration::from_millis(100));
    }
    drop(stream);
    Ok(())
}

fn render_samples<T, F>(
    output: &mut [T],
    stereo: &[f32],
    cursor: &AtomicUsize,
    output_channels: usize,
    convert: F,
) where
    F: Fn(f32) -> T,
{
    let channels = output_channels.max(1);
    let mut position = cursor.load(Ordering::Relaxed);

    for frame in output.chunks_mut(channels) {
        let left = stereo.get(position).copied().unwrap_or(0.0);
        let right = stereo.get(position + 1).copied().unwrap_or(0.0);

        if position < stereo.len() {
            position = (position + 2).min(stereo.len());
        }

        if channels == 1 {
            frame[0] = convert((left + right) * 0.5);
        } else {
            for (channel, sample) in frame.iter_mut().enumerate() {
                *sample = convert(match channel {
                    0 => left,
                    1 => right,
                    _ => 0.0,
                });
            }
        }
    }

    cursor.store(position, Ordering::Relaxed);
}

fn resample_to_stereo(
    input: &[f32],
    source_rate: u32,
    source_channels: usize,
    output_rate: u32,
) -> Vec<f32> {
    let channels = source_channels.max(1);
    let source_frames = input.len() / channels;
    if source_frames == 0 || source_rate == 0 || output_rate == 0 {
        return Vec::new();
    }

    let output_frames = ((source_frames as u128 * output_rate as u128) / source_rate as u128)
        .min(usize::MAX as u128) as usize;
    let mut output = Vec::with_capacity(output_frames.saturating_mul(2));

    for frame in 0..output_frames {
        let source_position = frame as f64 * source_rate as f64 / output_rate as f64;
        let first = (source_position.floor() as usize).min(source_frames - 1);
        let second = (first + 1).min(source_frames - 1);
        let fraction = (source_position - first as f64) as f32;
        let (left_a, right_a) = source_stereo_frame(input, first, channels);
        let (left_b, right_b) = source_stereo_frame(input, second, channels);
        output.push(left_a + (left_b - left_a) * fraction);
        output.push(right_a + (right_b - right_a) * fraction);
    }

    output
}

fn source_stereo_frame(input: &[f32], frame: usize, channels: usize) -> (f32, f32) {
    let offset = frame * channels;
    if channels == 1 {
        let mono = input.get(offset).copied().unwrap_or(0.0);
        (mono, mono)
    } else {
        (
            input.get(offset).copied().unwrap_or(0.0),
            input.get(offset + 1).copied().unwrap_or(0.0),
        )
    }
}
