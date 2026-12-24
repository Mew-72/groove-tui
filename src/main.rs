//! Groove terminal music player binary.
//!
//! Supports headless diagnostic modes (`--smoke`, `--smoke-engine`, `--probe`) and launches
//! the `ratatui` + `crossterm` TUI by default.

#[cfg(windows)]
mod smtc;
mod tui;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use groove_lib::library::LibraryStore;
use groove_lib::lyrics;
use groove_lib::paths;
use groove_lib::player::{Emitter, PlayerEngine};
use groove_lib::source::StreamSource;
use groove_lib::types::{
    LevelEvent, PlayerErrorEvent, PlayerStateEvent, PlayerStatus, PositionEvent, QueueEvent, Track,
};
use groove_lib::ytdlp;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use tui::{App, AppEvent};

#[derive(Default)]
struct EmitterShared {
    last_recorded_id: Option<String>,
    #[cfg(windows)]
    last_status: Option<PlayerStatus>,
    #[cfg(windows)]
    last_position_secs: f64,
    #[cfg(windows)]
    smtc: Option<smtc::SmtcHandle>,
}

/// Bridges `PlayerEngine` callbacks into the TUI `mpsc` channel, records plays into the
/// library off-thread, and forwards state/position updates to Windows SMTC when enabled.
struct ChannelEmitter {
    tx: Sender<AppEvent>,
    library: Arc<LibraryStore>,
    shared: Arc<Mutex<EmitterShared>>,
}

impl Emitter for ChannelEmitter {
    fn state(&self, e: &PlayerStateEvent) {
        let mut record_track: Option<Track> = None;
        #[cfg(windows)]
        let smtc_update: Option<(smtc::SmtcHandle, f64)>;

        {
            let mut guard = self.shared.lock().unwrap_or_else(|p| p.into_inner());
            #[cfg(windows)]
            {
                guard.last_status = Some(e.status);
            }
            if e.status == PlayerStatus::Playing {
                if let Some(track) = &e.track {
                    if guard.last_recorded_id.as_deref() != Some(track.id.as_str()) {
                        guard.last_recorded_id = Some(track.id.clone());
                        record_track = Some(track.clone());
                    }
                }
            }
            #[cfg(windows)]
            {
                smtc_update = guard
                    .smtc
                    .as_ref()
                    .map(|h| (h.clone(), guard.last_position_secs));
            }
        }

        if let Some(track) = record_track {
            let library = Arc::clone(&self.library);
            let tx = self.tx.clone();
            thread::spawn(move || {
                let updated = library.record_play(&track);
                let _ = tx.send(AppEvent::Library(updated));
            });
        }

        #[cfg(windows)]
        if let Some((handle, pos)) = smtc_update {
            handle.update(e.track.as_ref(), e.status, pos);
        }

        let _ = self.tx.send(AppEvent::State(e.clone()));
    }

    fn position(&self, e: &PositionEvent) {
        #[cfg(windows)]
        {
            let smtc_update = {
                let mut guard = self.shared.lock().unwrap_or_else(|p| p.into_inner());
                guard.last_position_secs = e.position_secs;
                guard
                    .smtc
                    .as_ref()
                    .zip(guard.last_status)
                    .map(|(h, st)| (h.clone(), st))
            };
            if let Some((handle, status)) = smtc_update {
                handle.update_position(status, e.position_secs);
            }
        }

        let _ = self.tx.send(AppEvent::Position(*e));
    }

    fn level(&self, _e: &LevelEvent) {
        // Sampled on demand via `engine.level()` during redraws to keep idle CPU at 0%.
    }

    fn error(&self, e: &PlayerErrorEvent) {
        let _ = self.tx.send(AppEvent::Error(e.clone()));
    }

    fn queue(&self, e: &QueueEvent) {
        let _ = self.tx.send(AppEvent::Queue(e.clone()));
    }
}

fn main() {
    groove_lib::updater::cleanup_old_binary();

    let mut startup_playlist: Option<String> = None;

    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 {
        match args[1].as_str() {
            "-p" | "--playlist" => {
                let url = args.get(2).map(|s| s.trim()).unwrap_or("");
                if url.is_empty() {
                    eprintln!("Usage: groove -p <playlist-url>");
                    std::process::exit(2);
                }
                startup_playlist = Some(url.to_string());
            }
            "--google-login" | "--google-sync" | "--google-logout" => {
                if let Err(error) = groove_lib::google::command(&args[1..]) {
                    eprintln!("Google: {error}");
                    std::process::exit(1);
                }
                return;
            }
            "--update" => {
                if let Err(err) = groove_lib::updater::run_update() {
                    eprintln!("update failed: {err:#}");
                    std::process::exit(1);
                }
                return;
            }
            "--version" | "-V" => {
                println!("groove {}", groove_lib::updater::CURRENT_VERSION);
                return;
            }
            "--smoke" => {
                let query = args[2..].join(" ");
                let code = run_smoke(&query);
                std::process::exit(code);
            }
            "--smoke-engine" => {
                let query = args[2..].join(" ");
                let code = run_smoke_engine(&query);
                std::process::exit(code);
            }
            "--probe" => {
                let query = args[2..].join(" ");
                let code = run_probe(&query);
                std::process::exit(code);
            }
            "--help" | "-h" => {
                print_usage();
                return;
            }
            _ => {}
        }
    }

    if let Err(err) = run_tui(startup_playlist) {
        eprintln!("groove: {err:#}");
        std::process::exit(1);
    }
}

fn print_usage() {
    println!("Groove v{} — terminal music player", groove_lib::updater::CURRENT_VERSION);
    println!();
    println!("Usage:");
    println!("  groove                      Launch the TUI");
    println!("  groove -p <playlist-url>    Load and play a public YouTube / YT Music playlist");
    println!("  groove --google-login FILE  Connect a Desktop OAuth client and import YouTube likes and playlists");
    println!("  groove --google-sync        Refresh your read-only YouTube library");
    println!("  groove --google-logout      Revoke access and clear imported data");
    println!("  groove --update             Update Groove to the latest GitHub Release");
    println!("  groove --version, -V        Print the current version");
    println!("  groove --smoke <query>      Headless search -> URL -> 3s Symphonia decode test");
    println!("  groove --smoke-engine <q>   Headless muted PlayerEngine lifecycle test");
    println!("  groove --probe <query>      Print search JSON and lyrics lookup probe");
}

fn run_tui(startup_playlist: Option<String>) -> anyhow::Result<()> {
    let library = Arc::new(LibraryStore::open(paths::data_dir().join("library.json")));
    let (tx, rx) = mpsc::channel::<AppEvent>();

    let status_tx = tx.clone();
    ytdlp::set_status_callback(Arc::new(move |msg| {
        let _ = status_tx.send(AppEvent::Status(msg));
    }));
    ytdlp::spawn_self_update();

    let emitter_shared = Arc::new(Mutex::new(EmitterShared::default()));

    let emitter = Arc::new(ChannelEmitter {
        tx: tx.clone(),
        library: Arc::clone(&library),
        shared: Arc::clone(&emitter_shared),
    });

    let engine = match PlayerEngine::new(emitter) {
        Ok(engine) => engine,
        Err(err) => {
            eprintln!("Could not initialize audio playback: {err:#}");
            eprintln!("Check that an audio output device is available and try again.");
            return Err(err);
        }
    };

    #[cfg(windows)]
    {
        if let Some(handle) = smtc::setup(Arc::clone(&engine)) {
            if let Ok(mut guard) = emitter_shared.lock() {
                guard.smtc = Some(handle);
            }
        }
    }

    let stop = Arc::new(AtomicBool::new(false));
    let input_stop = Arc::clone(&stop);
    let input_tx = tx.clone();
    let input_handle = thread::spawn(move || {
        while !input_stop.load(Ordering::Acquire) {
            match event::poll(Duration::from_millis(150)) {
                Ok(true) => match event::read() {
                    Ok(Event::Key(key)) if key.kind == KeyEventKind::Press
                        || (key.kind == KeyEventKind::Repeat
                            && key.modifiers == KeyModifiers::SHIFT
                            && matches!(key.code, KeyCode::Up | KeyCode::Down)) => {
                        if input_tx.send(AppEvent::Key(key)).is_err() {
                            break;
                        }
                    }
                    Ok(Event::Resize(_, _)) => {
                        if input_tx.send(AppEvent::Resize).is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(_) => break,
                },
                Ok(false) => {}
                Err(_) => break,
            }
        }
    });

    let mut app = App::new(engine, library, tx.clone());
    if let Some(url) = startup_playlist {
        app.spawn_playlist(url);
    }
    let result = tui::run(app, rx, Arc::clone(&stop));
    #[cfg(windows)]
    if let Ok(mut guard) = emitter_shared.lock() {
        if let Some(handle) = guard.smtc.take() {
            handle.shutdown();
        }
    }
    stop.store(true, Ordering::Release);
    let _ = input_handle.join();
    result
}

// ---------------------------------------------------------------------------
// Headless diagnostic CLI modes
// ---------------------------------------------------------------------------

fn run_smoke(query: &str) -> i32 {
    if query.trim().is_empty() {
        eprintln!("Usage: groove --smoke <query>");
        return 2;
    }
    println!("[smoke] searching for \"{query}\"...");
    let tracks = match ytdlp::search_tracks(query) {
        Ok(t) if !t.is_empty() => t,
        Ok(_) => {
            eprintln!("[smoke] no search results");
            return 1;
        }
        Err(e) => {
            eprintln!("[smoke] search failed: {e:#}");
            return 1;
        }
    };
    let track = &tracks[0];
    println!(
        "[smoke] picked: {} — {} ({})",
        track.title, track.artists, track.id
    );

    println!("[smoke] resolving stream URL...");
    let url = match ytdlp::resolve_stream_url(&track.id, false) {
        Ok(u) => u,
        Err(e) => {
            eprintln!("[smoke] URL resolution failed: {e:#}");
            return 1;
        }
    };
    let ext = ytdlp::extension_from_url(&url);
    println!("[smoke] resolved ({ext}) URL");

    let (source, handle) = match StreamSource::start(&url) {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("[smoke] stream start failed: {e:#}");
            return 1;
        }
    };

    let mss = MediaSourceStream::new(Box::new(source), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(ext);

    let probed = match symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    ) {
        Ok(p) => p,
        Err(e) => {
            let extra = handle.take_error().unwrap_or_default();
            eprintln!("[smoke] probe failed: {e} {extra}");
            handle.cancel();
            return 1;
        }
    };

    let mut format = probed.format;
    let Some(track_info) = format.default_track() else {
        eprintln!("[smoke] no default audio track");
        handle.cancel();
        return 1;
    };
    let track_id = track_info.id;
    let codec_params = track_info.codec_params.clone();
    let sample_rate = codec_params.sample_rate.unwrap_or(48_000) as f64;

    let mut decoder = match symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
    {
        Ok(d) => d,
        Err(e) => {
            eprintln!("[smoke] decoder init failed: {e}");
            handle.cancel();
            return 1;
        }
    };

    let mut decoded_frames: u64 = 0;
    let target_frames = (sample_rate * 3.0) as u64;
    let start = Instant::now();

    while decoded_frames < target_frames {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => {
                eprintln!("[smoke] packet error: {e}");
                handle.cancel();
                return 1;
            }
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => decoded_frames += decoded.frames() as u64,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => {
                eprintln!("[smoke] decode error: {e}");
                handle.cancel();
                return 1;
            }
        }
    }

    handle.cancel();
    let secs = decoded_frames as f64 / sample_rate;
    println!(
        "[smoke] OK: decoded {secs:.2}s ({decoded_frames} frames) in {:.2}s",
        start.elapsed().as_secs_f64()
    );
    0
}

struct PrintEmitter;

impl Emitter for PrintEmitter {
    fn state(&self, e: &PlayerStateEvent) {
        println!("[engine] state: {:?} {:?}", e.status, e.message);
    }
    fn position(&self, _e: &PositionEvent) {}
    fn level(&self, _e: &LevelEvent) {}
    fn error(&self, e: &PlayerErrorEvent) {
        eprintln!("[engine] error ({:?}): {}", e.kind, e.message);
    }
    fn queue(&self, _e: &QueueEvent) {}
}

fn run_smoke_engine(query: &str) -> i32 {
    if query.trim().is_empty() {
        eprintln!("Usage: groove --smoke-engine <query>");
        return 2;
    }
    let tracks = match ytdlp::search_tracks(query) {
        Ok(t) if !t.is_empty() => t,
        Ok(_) => {
            eprintln!("[smoke-engine] no search results");
            return 1;
        }
        Err(e) => {
            eprintln!("[smoke-engine] search failed: {e:#}");
            return 1;
        }
    };
    let track = tracks[0].clone();
    println!("[smoke-engine] picked: {} — {}", track.title, track.artists);

    let engine = match PlayerEngine::new(Arc::new(PrintEmitter)) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("[smoke-engine] engine init failed: {e:#}");
            return 1;
        }
    };
    engine.set_volume(0.0); // muted
    engine.play(track);

    let deadline = Instant::now() + Duration::from_secs(20);
    let mut playing = false;
    while Instant::now() < deadline {
        let snap = engine.snapshot();
        match snap.status {
            PlayerStatus::Playing => {
                playing = true;
                break;
            }
            PlayerStatus::Error => {
                eprintln!("[smoke-engine] playback error: {:?}", snap.message);
                return 1;
            }
            _ => thread::sleep(Duration::from_millis(100)),
        }
    }
    if !playing {
        eprintln!("[smoke-engine] timed out waiting for Playing state");
        return 1;
    }

    thread::sleep(Duration::from_millis(500));
    engine.pause();
    thread::sleep(Duration::from_millis(200));
    if engine.snapshot().status != PlayerStatus::Paused {
        eprintln!("[smoke-engine] expected Paused status");
        return 1;
    }

    engine.resume();
    thread::sleep(Duration::from_millis(200));
    if engine.snapshot().status != PlayerStatus::Playing {
        eprintln!("[smoke-engine] expected Playing status after resume");
        return 1;
    }

    engine.seek(15.0);
    thread::sleep(Duration::from_millis(800));
    let snap = engine.snapshot();
    println!(
        "[smoke-engine] OK: status={:?} pos={:.2}s dur={:.2}s",
        snap.status, snap.position_secs, snap.duration_secs
    );
    engine.pause();
    0
}

fn run_probe(query: &str) -> i32 {
    if query.trim().is_empty() {
        eprintln!("Usage: groove --probe <query>");
        return 2;
    }
    let tracks = match ytdlp::search_tracks(query) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("[probe] search failed: {e:#}");
            return 1;
        }
    };
    match serde_json::to_string_pretty(&tracks) {
        Ok(json) => println!("{json}"),
        Err(e) => eprintln!("[probe] json error: {e}"),
    }
    if let Some(first) = tracks.first() {
        let lyr = lyrics::fetch_lyrics(first);
        match serde_json::to_string_pretty(&lyr) {
            Ok(json) => println!("\n[probe] lyrics:\n{json}"),
            Err(e) => eprintln!("[probe] lyrics json error: {e}"),
        }
    }
    0
}
