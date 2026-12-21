// Groove desktop music player — Tauri 2 backend.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;
use std::time::Instant;

use tauri::{Emitter as TauriEmit, Manager};

use groove_lib::errors::IpcError;
use groove_lib::library::{Library, LibraryStore, PlaylistKind};
use groove_lib::player::{Emitter, PlayerEngine};
use groove_lib::types::{
    LevelEvent, LyricsPayload, PlayerErrorEvent, PlayerSnapshot, PlayerStateEvent, PlayerStatus,
    PositionEvent, QueueEvent, RepeatMode, Track,
};
use groove_lib::ytdlp;

#[cfg(windows)]
mod smtc;

/// Bridges the engine's typed events onto Tauri's event bus, and (on Windows) mirrors
/// state/position onto the System Media Transport Controls.
struct TauriEmitter {
    app: tauri::AppHandle,
    /// The library store, so a new track starting can be recorded in Recent.
    library: Arc<LibraryStore>,
    /// The id of the last track recorded in Recent, so a pause->resume of the same track
    /// does not re-record it. Only a different track id records a play.
    last_recorded: std::sync::Mutex<Option<String>>,
    #[cfg(windows)]
    smtc: std::sync::Arc<std::sync::Mutex<Option<smtc::SmtcHandle>>>,
    /// Latest position (f64 bits) so a state change can publish the right SMTC progress.
    #[cfg(windows)]
    last_position_bits: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl TauriEmitter {
    /// Records a play in Recent when a new track starts playing, then emits
    /// `library://changed`. A pause->resume of the same track does not re-record; playing
    /// A, then B, then A again moves A back to the top. The disk write runs on a worker
    /// thread so the emitter path (which may run on a timing-sensitive thread) never blocks.
    fn record_play_if_new(&self, e: &PlayerStateEvent) {
        if e.status != PlayerStatus::Playing {
            return;
        }
        let Some(track) = e.track.as_ref() else { return };
        {
            let mut last = match self.last_recorded.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if last.as_deref() == Some(track.id.as_str()) {
                return;
            }
            *last = Some(track.id.clone());
        }
        let library = Arc::clone(&self.library);
        let app = self.app.clone();
        let track = track.clone();
        std::thread::spawn(move || {
            let lib = library.record_play(&track);
            let _ = app.emit("library://changed", &lib);
        });
    }
}

impl Emitter for TauriEmitter {
    fn state(&self, e: &PlayerStateEvent) {
        let _ = self.app.emit("player://state", e);
        self.record_play_if_new(e);
        #[cfg(windows)]
        {
            if let Ok(guard) = self.smtc.lock() {
                if let Some(handle) = guard.as_ref() {
                    let pos = f64::from_bits(
                        self.last_position_bits.load(std::sync::atomic::Ordering::Relaxed),
                    );
                    handle.update(e.track.as_ref(), e.status, pos);
                }
            }
        }
    }
    fn position(&self, e: &PositionEvent) {
        let _ = self.app.emit("player://position", e);
        #[cfg(windows)]
        {
            self.last_position_bits
                .store(e.position_secs.to_bits(), std::sync::atomic::Ordering::Relaxed);
            if let Ok(guard) = self.smtc.lock() {
                if let Some(handle) = guard.as_ref() {
                    // The engine's position timer only emits while Playing, so a position
                    // event always means Playing; pause/stop arrive as state events instead.
                    handle.update_position(
                        groove_lib::types::PlayerStatus::Playing,
                        e.position_secs,
                    );
                }
            }
        }
    }
    fn level(&self, e: &LevelEvent) {
        let _ = self.app.emit("player://level", e);
    }
    fn error(&self, e: &PlayerErrorEvent) {
        let _ = self.app.emit("player://error", e);
    }
    fn queue(&self, e: &QueueEvent) {
        let _ = self.app.emit("player://queue", e);
    }
}

type Engine = Arc<PlayerEngine>;

// ---- commands --------------------------------------------------------------------------

/// Runs blocking work on its own thread so the Tauri main (UI) thread never waits on the
/// network. A plain thread (not the async runtime) because RustyPipe search and reqwest's
/// blocking client each drive their own runtime.
async fn off_main<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, IpcError> + Send + 'static,
) -> Result<T, IpcError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    rx.await
        .unwrap_or_else(|_| Err(IpcError::from(anyhow::anyhow!("background worker stopped"))))
}

// ---- home feed (contract v5; cached 30 min in groove_lib::feed, stale on error) ----

#[tauri::command(rename_all = "snake_case")]
async fn feed_charts(country: Option<String>) -> Result<Vec<Track>, IpcError> {
    off_main(move || groove_lib::feed::charts(country.as_deref())).await
}

#[tauri::command(rename_all = "snake_case")]
async fn feed_new_releases() -> Result<Vec<groove_lib::types::FeedAlbum>, IpcError> {
    off_main(groove_lib::feed::new_releases).await
}

#[tauri::command(rename_all = "snake_case")]
async fn feed_radio(track_id: String) -> Result<Vec<Track>, IpcError> {
    off_main(move || groove_lib::feed::radio(&track_id)).await
}

#[tauri::command(rename_all = "snake_case")]
async fn feed_album(album_id: String) -> Result<Vec<Track>, IpcError> {
    off_main(move || groove_lib::feed::album(&album_id)).await
}

#[tauri::command(rename_all = "snake_case")]
async fn export_youtube_cookies() -> Result<serde_json::Value, IpcError> {
    let message = ytdlp::export_youtube_cookies()
        .map_err(IpcError::from)?;
    Ok(serde_json::json!({ "message": message }))
}

#[tauri::command]
async fn search(query: String) -> Result<Vec<Track>, IpcError> {
    let tracks = off_main(move || ytdlp::search_tracks(&query).map_err(IpcError::from)).await?;
    // The top song is the likeliest click: resolve its stream URL now.
    if let Some(top) = tracks.iter().find(|t| !t.from_youtube).or(tracks.first()) {
        ytdlp::prefetch_stream_url(&top.id);
    }
    Ok(tracks)
}

#[tauri::command]
fn play(track: Track, engine: tauri::State<Engine>) {
    engine.play(track);
}

#[tauri::command]
fn pause(engine: tauri::State<Engine>) {
    engine.pause();
}

#[tauri::command]
fn resume(engine: tauri::State<Engine>) {
    engine.resume();
}

#[tauri::command]
fn seek(secs: f64, engine: tauri::State<Engine>) {
    engine.seek(secs);
}

#[tauri::command]
fn set_volume(volume: f32, engine: tauri::State<Engine>) {
    engine.set_volume(volume);
}

#[tauri::command]
fn next(engine: tauri::State<Engine>) {
    engine.next();
}

#[tauri::command]
fn previous(engine: tauri::State<Engine>) {
    engine.previous();
}

#[tauri::command]
fn enqueue(track: Track, engine: tauri::State<Engine>) {
    engine.enqueue(track);
}

#[tauri::command]
fn set_queue(tracks: Vec<Track>, engine: tauri::State<Engine>) {
    engine.set_queue(tracks);
}

#[tauri::command]
fn set_repeat(mode: RepeatMode, engine: tauri::State<Engine>) {
    engine.set_repeat(mode);
}

#[tauri::command]
fn get_state(engine: tauri::State<Engine>) -> PlayerSnapshot {
    engine.snapshot()
}

#[tauri::command]
async fn get_lyrics(
    track: Track,
    engine: tauri::State<'_, Engine>,
) -> Result<Option<LyricsPayload>, IpcError> {
    let engine = Arc::clone(&engine);
    off_main(move || engine.get_lyrics(&track)).await
}

// ---- library commands ------------------------------------------------------------------

type LibState<'a> = tauri::State<'a, Arc<LibraryStore>>;

#[tauri::command(rename_all = "snake_case")]
fn library_get(library: LibState) -> Library {
    library.snapshot()
}

#[tauri::command(rename_all = "snake_case")]
fn library_set_liked(
    track: Track,
    liked: bool,
    library: LibState,
    app: tauri::AppHandle,
) -> Result<Library, IpcError> {
    emit_library(library.set_liked(&track, liked)?, &app)
}

#[tauri::command(rename_all = "snake_case")]
fn playlist_create(
    name: String,
    tracks: Vec<Track>,
    kind: Option<PlaylistKind>,
    library: LibState,
    app: tauri::AppHandle,
) -> Result<Library, IpcError> {
    emit_library(library.create_playlist(&name, tracks, kind.unwrap_or_default())?, &app)
}

#[tauri::command(rename_all = "snake_case")]
fn playlist_move(
    id: String,
    track_id: String,
    to: usize,
    library: LibState,
    app: tauri::AppHandle,
) -> Result<Library, IpcError> {
    emit_library(library.move_in_playlist(&id, &track_id, to)?, &app)
}

#[tauri::command(rename_all = "snake_case")]
fn playlist_rename(
    id: String,
    name: String,
    library: LibState,
    app: tauri::AppHandle,
) -> Result<Library, IpcError> {
    emit_library(library.rename_playlist(&id, &name)?, &app)
}

#[tauri::command(rename_all = "snake_case")]
fn playlist_delete(id: String, library: LibState, app: tauri::AppHandle) -> Result<Library, IpcError> {
    emit_library(library.delete_playlist(&id)?, &app)
}

#[tauri::command(rename_all = "snake_case")]
fn playlist_add(
    id: String,
    track: Track,
    library: LibState,
    app: tauri::AppHandle,
) -> Result<Library, IpcError> {
    emit_library(library.add_to_playlist(&id, track)?, &app)
}

#[tauri::command(rename_all = "snake_case")]
fn playlist_remove(
    id: String,
    track_id: String,
    library: LibState,
    app: tauri::AppHandle,
) -> Result<Library, IpcError> {
    emit_library(library.remove_from_playlist(&id, &track_id)?, &app)
}

#[tauri::command(rename_all = "snake_case")]
fn recent_clear(library: LibState, app: tauri::AppHandle) -> Result<Library, IpcError> {
    emit_library(library.clear_recent()?, &app)
}

/// Emits `library://changed` with `lib`, then returns it as the command result.
fn emit_library(lib: Library, app: &tauri::AppHandle) -> Result<Library, IpcError> {
    let _ = app.emit("library://changed", &lib);
    Ok(lib)
}

// ---- entry -----------------------------------------------------------------------------

fn main() {
    // Hidden smoke test: `--smoke "<query>"` — no window.
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--probe") {
        let query = args.get(pos + 1).cloned().unwrap_or_default();
        std::process::exit(run_probe(&query));
    }
    if let Some(pos) = args.iter().position(|a| a == "--smoke-engine") {
        let query = args.get(pos + 1).cloned().unwrap_or_default();
        std::process::exit(run_engine_smoke(&query));
    }
    if let Some(pos) = args.iter().position(|a| a == "--smoke") {
        let query = args.get(pos + 1).cloned().unwrap_or_default();
        std::process::exit(run_smoke(&query));
    }

    // Hidden SMTC verification: `--smoke-smtc "<query>"` launches the full app with the main
    // window HIDDEN, volume muted, searches and auto-plays the top song, so the Windows media
    // session is published without any UI input. The app self-exits after a timeout.
    let smoke_smtc = args
        .iter()
        .position(|a| a == "--smoke-smtc")
        .map(|pos| args.get(pos + 1).cloned().unwrap_or_default());

    run_app(smoke_smtc);
}

fn run_app(smoke_smtc: Option<String>) {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            // Keep the bundled yt-dlp current (at most daily, in the background).
            ytdlp::spawn_self_update();

            // Build the library store BEFORE the emitter: the emitter records plays into it.
            let library = Arc::new(LibraryStore::open(
                groove_lib::paths::data_dir().join("library.json"),
            ));
            app.manage(Arc::clone(&library));

            #[cfg(windows)]
            let smtc_slot: std::sync::Arc<std::sync::Mutex<Option<smtc::SmtcHandle>>> =
                std::sync::Arc::new(std::sync::Mutex::new(None));

            let emitter: Arc<dyn Emitter> = Arc::new(TauriEmitter {
                app: app.handle().clone(),
                library: Arc::clone(&library),
                last_recorded: std::sync::Mutex::new(None),
                #[cfg(windows)]
                smtc: std::sync::Arc::clone(&smtc_slot),
                #[cfg(windows)]
                last_position_bits: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            });
            let engine = PlayerEngine::new(emitter)?;
            app.manage(Arc::clone(&engine));

            // Set up the Windows System Media Transport Controls now that the main window
            // (and its HWND + message pump) exists. Failure is non-fatal: the app runs
            // without media-key support.
            #[cfg(windows)]
            {
                let handle = smtc::setup(app.handle(), Arc::clone(&engine));
                if let Ok(mut slot) = smtc_slot.lock() {
                    *slot = handle;
                }
            }

            // SMTC smoke mode: hide the window, mute, auto-play the top song on a worker
            // thread, and self-exit after a bounded lifetime so the process never lingers.
            if let Some(query) = smoke_smtc.clone() {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
                let engine = Arc::clone(&engine);
                let app_handle = app.handle().clone();
                std::thread::spawn(move || {
                    engine.set_volume(0.0);
                    match ytdlp::search_tracks(&query) {
                        Ok(results) => {
                            // Songs first; seed a small queue so Next has somewhere to go.
                            let songs: Vec<Track> =
                                results.into_iter().filter(|t| !t.from_youtube).take(4).collect();
                            match songs.split_first() {
                                Some((first, rest)) => {
                                    println!(
                                        "smoke-smtc: playing \"{}\" by {} (+{} queued)",
                                        first.title,
                                        first.artists,
                                        rest.len()
                                    );
                                    engine.play(first.clone());
                                    if !rest.is_empty() {
                                        engine.set_queue(rest.to_vec());
                                    }
                                }
                                None => eprintln!("smoke-smtc: no song results for \"{query}\""),
                            }
                        }
                        Err(e) => eprintln!("smoke-smtc: search failed: {e:#}"),
                    }
                    // Keep the message pump alive long enough for the OS session to publish
                    // and for the PowerShell verifier to drive it, then exit cleanly.
                    std::thread::sleep(std::time::Duration::from_secs(40));
                    app_handle.exit(0);
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // The mini player is a satellite of the main window: when the main window goes,
            // close it too (it would otherwise keep the app alive with nothing to control).
            if window.label() == "main"
                && matches!(
                    event,
                    tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
                )
            {
                if let Some(mini) = window.app_handle().get_webview_window("mini") {
                    let _ = mini.close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            search, play, pause, resume, seek, set_volume, next, previous, enqueue, set_queue,
            set_repeat, get_state, get_lyrics, library_get, library_set_liked, playlist_create,
            playlist_rename, playlist_delete, playlist_add, playlist_remove, playlist_move,
            recent_clear,
            feed_charts, feed_new_releases, feed_radio, feed_album,
            export_youtube_cookies
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Groove application");
}

/// Runs the headless smoke test. Returns the process exit code.
fn run_smoke(query: &str) -> i32 {
    use std::io::ErrorKind as IoErrorKind;
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::errors::Error as SymphoniaError;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    use groove_lib::source::StreamSource;

    if query.trim().is_empty() {
        eprintln!("smoke: empty query");
        return 1;
    }

    // 1. Search.
    let t0 = Instant::now();
    let results = match ytdlp::search_tracks(query) {
        Ok(r) => r,
        Err(e) => {
            let err = IpcError::from(e);
            eprintln!("smoke: search failed [{:?}]: {}", err.kind, err.message);
            return 1;
        }
    };
    let search_ms = t0.elapsed().as_millis();
    let mut results = results;
    let first = match results.iter().position(|t| !t.from_youtube) {
        Some(i) => results.remove(i),
        None if !results.is_empty() => results.remove(0),
        None => {
            eprintln!("smoke: no results for \"{query}\"");
            return 1;
        }
    };
    println!("smoke: picked \"{}\" by {} ({})", first.title, first.artists, first.id);

    // 2. Resolve URL.
    let t1 = Instant::now();
    let url = match ytdlp::resolve_stream_url(&first.id, false) {
        Ok(u) => u,
        Err(e) => {
            let err = IpcError::from(e);
            eprintln!("smoke: url lookup failed [{:?}]: {}", err.kind, err.message);
            return 1;
        }
    };
    let url_ms = t1.elapsed().as_millis();

    // 3. Stream-decode until ~3 s of audio decoded (or EOF).
    let t2 = Instant::now();
    let extension = ytdlp::extension_from_url(&url);
    let (source, handle) = match StreamSource::start(&url) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("smoke: stream start failed: {e:#}");
            return 1;
        }
    };
    let mss = MediaSourceStream::new(Box::new(source), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(extension);

    let probed = match symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    ) {
        Ok(p) => p,
        Err(e) => {
            let msg = handle.take_error().unwrap_or_else(|| format!("{e}"));
            let err = IpcError::new(msg);
            eprintln!("smoke: probe failed [{:?}]: {}", err.kind, err.message);
            return 1;
        }
    };

    let mut format = probed.format;
    let track_id = match format.default_track() {
        Some(t) => t.id,
        None => {
            eprintln!("smoke: no default track");
            return 1;
        }
    };
    let codec_params = format.default_track().unwrap().codec_params.clone();
    let mut decoder = match symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
    {
        Ok(d) => d,
        Err(e) => {
            eprintln!("smoke: unsupported codec: {e}");
            return 1;
        }
    };

    let mut rate = 0u32;
    let mut channels = 0usize;
    let mut decoded_frames: u64 = 0;
    let mut sample_buffer: Option<SampleBuffer<f32>> = None;
    let mut first_audio_ms: Option<u128> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(e)) if e.kind() == IoErrorKind::UnexpectedEof => break,
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => {
                let msg = handle.take_error().unwrap_or_else(|| format!("{e}"));
                let err = IpcError::new(msg);
                eprintln!("smoke: read failed [{:?}]: {}", err.kind, err.message);
                return 1;
            }
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                if sample_buffer.is_none() {
                    rate = decoded.spec().rate;
                    channels = decoded.spec().channels.count();
                    sample_buffer =
                        Some(SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec()));
                    first_audio_ms = Some(t2.elapsed().as_millis());
                }
                let sbuf = sample_buffer.as_mut().unwrap();
                sbuf.copy_interleaved_ref(decoded);
                decoded_frames += (sbuf.samples().len() / channels.max(1)) as u64;
                if rate > 0 && decoded_frames >= (rate as u64 * 3) {
                    break; // ~3 s decoded
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::IoError(e)) if e.kind() == IoErrorKind::UnexpectedEof => break,
            Err(e) => {
                eprintln!("smoke: decode failed: {e}");
                return 1;
            }
        }
    }
    handle.cancel();

    let decoded_secs = if rate > 0 { decoded_frames as f64 / rate as f64 } else { 0.0 };
    println!(
        "smoke: OK  search={search_ms} ms  url={url_ms} ms  first_audio={} ms  decoded={decoded_secs:.1} s @ {rate} Hz / {channels} ch",
        first_audio_ms.unwrap_or(0)
    );
    0
}

/// Records engine events for `--smoke-engine` (no window, output muted).
#[derive(Default)]
struct ProbeEmitter {
    statuses: std::sync::Mutex<Vec<String>>,
    errors: std::sync::Mutex<Vec<String>>,
}

impl Emitter for ProbeEmitter {
    fn state(&self, e: &PlayerStateEvent) {
        self.statuses.lock().unwrap().push(format!("{:?}", e.status).to_lowercase());
    }
    fn position(&self, _e: &PositionEvent) {}
    fn level(&self, _e: &LevelEvent) {}
    fn error(&self, e: &PlayerErrorEvent) {
        self.errors.lock().unwrap().push(e.message.clone());
    }
    fn queue(&self, _e: &QueueEvent) {}
}

/// Hidden engine smoke test: play (muted) -> pause holds position -> resume -> seek in place.
fn run_engine_smoke(query: &str) -> i32 {
    use std::thread::sleep;
    use std::time::Duration;
    use groove_lib::types::PlayerStatus;

    let probe = Arc::new(ProbeEmitter::default());
    let engine = match PlayerEngine::new(probe.clone()) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("engine: audio init failed: {e:#}");
            return 1;
        }
    };
    engine.set_volume(0.0);
    let track = match ytdlp::search_tracks(query) {
        Ok(r) => match r.into_iter().find(|t| !t.from_youtube) {
            Some(t) => t,
            None => {
                eprintln!("engine: no song results");
                return 1;
            }
        },
        Err(e) => {
            eprintln!("engine: search failed: {e:#}");
            return 1;
        }
    };
    println!("engine: playing \"{}\"", track.title);

    let wait_for = |want: PlayerStatus, secs: u64| -> bool {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            let s = engine.snapshot().status;
            if s == want {
                return true;
            }
            if s == PlayerStatus::Error {
                return false;
            }
            sleep(Duration::from_millis(20));
        }
        false
    };

    let t0 = Instant::now();
    engine.play(track);
    if !wait_for(PlayerStatus::Playing, 30) {
        eprintln!("engine: never reached playing; errors={:?}", probe.errors.lock().unwrap());
        return 1;
    }
    println!("engine: playing after {} ms", t0.elapsed().as_millis());
    sleep(Duration::from_millis(2000));
    let p1 = engine.snapshot().position_secs;

    engine.pause();
    sleep(Duration::from_millis(100));
    let held = engine.snapshot().position_secs;
    sleep(Duration::from_millis(1500));
    let held_after = engine.snapshot().position_secs;
    let pause_ok = (held_after - held).abs() < 0.02;
    println!("engine: before pause {p1:.2}s, paused {held:.2}s -> {held_after:.2}s after 1.5 s: {}", if pause_ok { "held" } else { "DRIFTED" });

    engine.resume();
    sleep(Duration::from_millis(1000));
    let resumed = engine.snapshot().position_secs;
    let resume_ok = resumed > held_after + 0.7 && resumed < held_after + 1.3;
    println!("engine: 1 s after resume {resumed:.2}s: {}", if resume_ok { "ok" } else { "WRONG" });

    let marks = probe.statuses.lock().unwrap().len();
    let t1 = Instant::now();
    engine.seek(60.0);
    let mut seek_ms = None;
    while t1.elapsed() < Duration::from_secs(10) {
        let p = engine.snapshot().position_secs;
        if (60.0..61.5).contains(&p) {
            seek_ms = Some(t1.elapsed().as_millis());
            break;
        }
        sleep(Duration::from_millis(5));
    }
    sleep(Duration::from_millis(1000));
    let after_seek = engine.snapshot().position_secs;
    let new_statuses: Vec<String> = probe.statuses.lock().unwrap()[marks..].to_vec();
    let seek_ok = seek_ms.is_some() && after_seek > 60.5 && after_seek < 62.5 && !new_statuses.iter().any(|s| s == "loading");
    println!(
        "engine: seek to 60 s landed in {} ms, 1 s later {after_seek:.2}s, states during seek {:?}: {}",
        seek_ms.map(|m| m.to_string()).unwrap_or_else(|| "never".into()),
        new_statuses,
        if seek_ok { "ok" } else { "WRONG" }
    );

    if pause_ok && resume_ok && seek_ok {
        println!("engine: OK");
        0
    } else {
        1
    }
}
/// Hidden diagnostic: prints search results as JSON, then the lyrics lookup for the top song.
fn run_probe(query: &str) -> i32 {
    let tracks = match ytdlp::search_tracks(query) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("probe: search failed: {e:#}");
            return 1;
        }
    };
    println!("{}", serde_json::to_string_pretty(&tracks).unwrap_or_default());
    if let Some(top) = tracks.iter().find(|t| !t.from_youtube) {
        let t0 = Instant::now();
        let lyrics = groove_lib::lyrics::fetch_lyrics(top);
        println!(
            "probe: lyrics for {:?} / {:?} ({:?} s) in {} ms -> {}",
            top.title,
            top.artists,
            top.duration_secs,
            t0.elapsed().as_millis(),
            match &lyrics {
                Some(l) => format!(
                    "synced={} plain={} source={:?}",
                    l.synced_lrc.as_ref().map(|s| s.len()).unwrap_or(0),
                    l.plain.as_ref().map(|s| s.len()).unwrap_or(0),
                    l.source
                ),
                None => "NONE".into(),
            }
        );
    }
    0
}