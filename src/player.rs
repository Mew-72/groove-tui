//! The player engine: owns the queue state machine and the audio output, resolves + streams
//! tracks, drives playback position, and emits all `player://*` events through an [`Emitter`].

use std::io::ErrorKind as IoErrorKind;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};

/// Length of the fade used around seeks and track switches.
const FADE_MS: u64 = 18;

enum Push {
    Done,
    Seek,
    Stale,
}

enum Drain {
    Finished,
    Seek,
    Stale,
}

fn ts_secs(tb: TimeBase, ts: u64) -> f64 {
    let t = tb.calc_time(ts);
    t.seconds as f64 + t.frac
}

use crate::audio::AudioEngine;
use crate::errors::{classify, IpcError};
use crate::queue::{QueueState, Transition};
use crate::resample::StreamResampler;
use crate::source::{DownloadHandle, StreamSource};
use crate::types::{
    LevelEvent, PlayerSnapshot, PlayerStateEvent, PlayerStatus, PositionEvent, QueueEvent,
    RepeatMode, Track,
};
use crate::{ytdlp, lyrics, types::LyricsPayload};

/// Sink for the typed player events.
pub trait Emitter: Send + Sync + 'static {
    fn state(&self, e: &PlayerStateEvent);
    fn position(&self, e: &PositionEvent);
    fn level(&self, e: &LevelEvent);
    fn error(&self, e: &crate::types::PlayerErrorEvent);
    fn queue(&self, e: &QueueEvent);
}

/// Playback runtime state protected by one mutex.
struct Inner {
    queue: QueueState,
    status: PlayerStatus,
    message: Option<String>,
    duration_secs: f64,
    /// Seconds offset of the current decode start (seek base).
    base_secs: f64,
}

pub struct PlayerEngine {
    inner: Mutex<Inner>,
    audio: Arc<AudioEngine>,
    emitter: Arc<dyn Emitter>,
    /// Incremented on every load/seek; stale decode threads exit when it changes.
    load_token: Arc<AtomicU64>,
    /// Set while a decode thread is actively producing.
    playing: Arc<AtomicBool>,
    /// Token of the load whose decode loop is alive (0 = none); seeks go to it.
    decoding: AtomicU64,
    /// Latest seek target for the live decode loop (newest wins).
    seek_req: Mutex<Option<f64>>,
    fade_ms: AtomicU64,
    normalize: AtomicBool,
}

impl PlayerEngine {
    pub fn new(emitter: Arc<dyn Emitter>) -> anyhow::Result<Arc<Self>> {
        let audio = Arc::new(AudioEngine::new()?);
        let engine = Self::with_audio(emitter, audio);
        engine.start_position_timer();
        Ok(engine)
    }

    fn with_audio(emitter: Arc<dyn Emitter>, audio: Arc<AudioEngine>) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(Inner {
                queue: QueueState::new(),
                status: PlayerStatus::Idle,
                message: None,
                duration_secs: 0.0,
                base_secs: 0.0,
            }),
            audio,
            emitter,
            load_token: Arc::new(AtomicU64::new(0)),
            playing: Arc::new(AtomicBool::new(false)),
            decoding: AtomicU64::new(0),
            seek_req: Mutex::new(None),
            fade_ms: AtomicU64::new(0),
            normalize: AtomicBool::new(false),
        })
    }

    // ---- event helpers ------------------------------------------------------------------

    fn emit_state(&self, inner: &Inner) {
        self.emitter.state(&PlayerStateEvent {
            status: inner.status,
            track: inner.queue.current.clone(),
            message: inner.message.clone(),
        });
    }

    fn emit_queue(&self, inner: &Inner) {
        self.emitter.queue(&QueueEvent {
            upcoming: inner.queue.upcoming.clone(),
            history: inner.queue.history.clone(),
        });
    }

    fn current_position(&self, inner: &Inner) -> f64 {
        let frames = self.audio.frames_played() as f64;
        // Frames are counted as they leave the ring, but they are heard one device buffer later:
        // subtract that delay or lyrics and the seek bar run ahead of the sound.
        let played = (frames / self.audio.output_rate() as f64 - self.audio.output_latency_secs()).max(0.0);
        let pos = (inner.base_secs + played).max(0.0);
        if inner.duration_secs > 0.0 {
            pos.min(inner.duration_secs)
        } else {
            pos
        }
    }

    fn emit_position(&self, inner: &Inner) {
        self.emitter.position(&PositionEvent {
            position_secs: self.current_position(inner),
            duration_secs: inner.duration_secs,
        });
    }

    // ---- background timers --------------------------------------------------------------

    fn start_position_timer(self: &Arc<Self>) {
        let engine = Arc::clone(self);
        thread::spawn(move || loop {
            thread::sleep(Duration::from_millis(125)); // ~8 Hz
            let inner = engine.inner.lock().unwrap();
            if inner.status == PlayerStatus::Playing {
                engine.emit_position(&inner);
            }
        });
    }

    // ---- transitions --------------------------------------------------------------------

    fn apply(self: &Arc<Self>, transition: Transition) {
        match transition {
            Transition::Play(track) => self.load(track, 0.0),
            Transition::RestartCurrent => {
                let track = { self.inner.lock().unwrap().queue.current.clone() };
                if let Some(track) = track {
                    self.load(track, 0.0);
                }
            }
            Transition::Idle => {
                let mut inner = self.inner.lock().unwrap();
                self.load_token.fetch_add(1, Ordering::AcqRel);
                self.playing.store(false, Ordering::Release);
                self.audio.fade_out();
                self.audio.flush();
                inner.status = PlayerStatus::Idle;
                inner.message = None;
                inner.base_secs = inner.duration_secs; // position pinned at duration
                self.emit_state(&inner);
                self.emit_position(&inner);
                self.emitter.level(&LevelEvent { level: 0.0 });
            }
            Transition::None => {}
        }
    }

    /// Loads a track and starts streaming playback from `start_secs`.
    fn load(self: &Arc<Self>, track: Track, start_secs: f64) {
        let token = self.load_token.fetch_add(1, Ordering::AcqRel) + 1;

        {
            let mut inner = self.inner.lock().unwrap();
            inner.status = PlayerStatus::Loading;
            inner.message = None;
            inner.duration_secs = track.duration_secs.map(|d| d as f64).unwrap_or(0.0);
            inner.base_secs = start_secs;
            self.emit_state(&inner);
            self.emitter.position(&PositionEvent {
                position_secs: start_secs,
                duration_secs: inner.duration_secs,
            });
        }

        if let Ok(mut s) = self.seek_req.lock() {
            *s = None;
        }
        // Fade the current audio out; the worker flushes once the fade is done.
        self.audio.set_paused(false);
        self.audio.fade_out();
        self.audio.reset_level();
        self.playing.store(false, Ordering::Release);

        // Prefetch the next queued track's URL in the background.
        self.prefetch_next();

        let engine = Arc::clone(self);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(FADE_MS));
            if token != engine.load_token.load(Ordering::Acquire) {
                return;
            }
            engine.audio.flush();
            engine.decoding.store(token, Ordering::Release);
            engine.stream_and_decode(track, start_secs, token);
        });
    }

    /// Prefetches the URL of the next upcoming track (best effort, non-blocking).
    fn prefetch_next(self: &Arc<Self>) {
        let next = {
            let inner = self.inner.lock().unwrap();
            inner
                .queue
                .upcoming
                .first()
                .filter(|t| !t.is_local())
                .map(|t| t.id.clone())
        };
        if let Some(id) = next {
            thread::spawn(move || {
                let _ = ytdlp::resolve_stream_url(&id, false);
            });
        }
    }

    fn fail(self: &Arc<Self>, token: u64, message: String) {
        let _ = self.decoding.compare_exchange(token, 0, Ordering::AcqRel, Ordering::Acquire);
        if token != self.load_token.load(Ordering::Acquire) {
            return;
        }
        let kind = classify(&message);
        self.emitter.error(&crate::types::PlayerErrorEvent { kind, message: message.clone() });
        let mut inner = self.inner.lock().unwrap();
        inner.status = PlayerStatus::Error;
        inner.message = Some(message);
        self.emit_state(&inner);
    }

    /// The streaming decode loop: resolve URL (or open local file), decode into the
    /// ring buffer, honoring seeks via a changed load token, until EOF or cancellation.
    fn stream_and_decode(self: &Arc<Self>, track: Track, start_secs: f64, token: u64) {
        if let Some(local_path) = track.local_path() {
            if token != self.load_token.load(Ordering::Acquire) {
                return;
            }
            if let Err(e) = self.decode_from_local(local_path, &track, start_secs, token) {
                if token == self.load_token.load(Ordering::Acquire) {
                    self.fail(token, e);
                }
            }
            return;
        }

        // 1. Resolve URL (with one 403 retry using a fresh, force-ipv4 URL).
        let url = match ytdlp::resolve_stream_url(&track.id, false) {
            Ok(u) => u,
            Err(e) => return self.fail(token, format!("{e:#}")),
        };
        if token != self.load_token.load(Ordering::Acquire) {
            return;
        }

        if let Err(e) = self.decode_from_url(&url, &track, start_secs, token) {
            // On a server rejection (403), retry once with a fresh force-ipv4 URL.
            if e.contains("403") || e.to_lowercase().contains("rejected") {
                ytdlp::cache_invalidate(&track.id);
                match ytdlp::resolve_stream_url(&track.id, true) {
                    Ok(fresh) => {
                        if token != self.load_token.load(Ordering::Acquire) {
                            return;
                        }
                        if let Err(e2) = self.decode_from_url(&fresh, &track, start_secs, token) {
                            self.fail(token, e2);
                        }
                    }
                    Err(e2) => self.fail(token, format!("{e2:#}")),
                }
            } else if token == self.load_token.load(Ordering::Acquire) {
                self.fail(token, e);
            }
        }
    }

    /// Decodes a local audio file into the ring buffer.
    fn decode_from_local(
        self: &Arc<Self>,
        local_path: &str,
        track: &Track,
        start_secs: f64,
        token: u64,
    ) -> Result<(), String> {
        let path = std::path::Path::new(local_path);
        let file = std::fs::File::open(path)
            .map_err(|e| format!("Could not open local file '{local_path}': {e}"))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(&ext.to_ascii_lowercase());
        }
        self.decode_stream(mss, hint, None, track, start_secs, token, false)
    }

    /// Decodes one URL into the ring buffer. Returns Err(message) on a real failure; returns
    /// Ok(()) at the end of the track or when a newer load superseded this one.
    ///
    /// Seeks are handled INSIDE this loop (no new download, no 'loading' state): the
    /// already-downloaded bytes are kept, the container seeks, the ring is faded and flushed.
    fn decode_from_url(
        self: &Arc<Self>,
        url: &str,
        track: &Track,
        start_secs: f64,
        token: u64,
    ) -> Result<(), String> {
        let extension = ytdlp::extension_from_url(url);
        let (source, handle) = StreamSource::start(url).map_err(|e| format!("{e:#}"))?;

        let mss = MediaSourceStream::new(Box::new(source), Default::default());
        let mut hint = Hint::new();
        hint.with_extension(extension);

        self.decode_stream(mss, hint, Some(&handle), track, start_secs, token, false)
    }

    /// Shared Symphonia decode loop for both remote progressive streams and local files.
    fn decode_stream(
        self: &Arc<Self>,
        mss: MediaSourceStream,
        hint: Hint,
        handle: Option<&DownloadHandle>,
        track: &Track,
        start_secs: f64,
        token: u64,
        mut joining: bool,
    ) -> Result<(), String> {
        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
            .map_err(|e| {
                if let Some(msg) = handle.and_then(|h| h.take_error()) {
                    msg
                } else {
                    format!("Could not identify the audio format: {e}")
                }
            })?;

        let mut format = probed.format;
        let track_info = format
            .default_track()
            .ok_or_else(|| "No default audio track was found".to_string())?;
        let track_id = track_info.id;
        let codec_params = track_info.codec_params.clone();
        let time_base = codec_params.time_base;

        let mut decoder = symphonia::default::get_codecs()
            .make(&codec_params, &DecoderOptions::default())
            .map_err(|e| format!("Unsupported audio codec: {e}"))?;

        // The container's duration is exact; the search result's is rounded (or missing).
        let mut duration = track.duration_secs.unwrap_or_default() as f64;
        if let (Some(tb), Some(n)) = (time_base, codec_params.n_frames) {
            let secs = ts_secs(tb, n);
            if secs > 1.0 && token == self.load_token.load(Ordering::Acquire) {
                duration = secs;
                if !joining { self.inner.lock().unwrap().duration_secs = secs; }
            }
        }

        let output_rate = self.audio.output_rate();
        let mut resampler: Option<StreamResampler> = None;
        let mut out: Vec<f32> = Vec::with_capacity(8192);
        let mut sample_buffer: Option<SampleBuffer<f32>> = None;
        let mut source_channels = 0usize;
        let mut started = false;
        let mut lead = Vec::new();
        let fade = self.fade_ms.load(Ordering::Relaxed) as usize * output_rate as usize / 1000;
        let mut leveler = crate::transition::Leveler::default();
        // Discard packets before this timestamp (fallback when the container cannot seek).
        let mut skip_until: Option<u64> = None;
        let mut pending_seek = (start_secs > 0.0).then_some(start_secs);

        loop {
            if token != self.load_token.load(Ordering::Acquire) {
                if let Some(h) = handle {
                    h.cancel();
                }
                return Ok(());
            }

            // A seek during preparation reloads the still-current track with a new token.
            if joining && self.seek_pending() { return Err("Seek pending".into()); }
            // ---- seek ---------------------------------------------------------------
            if let Some(target) = pending_seek.take().or_else(|| self.take_seek()) {
                if started {
                    self.fade_and_flush();
                }
                skip_until = None;
                let base = match format.seek(
                    SeekMode::Coarse,
                    SeekTo::Time { time: Time::from(target), track_id: Some(track_id) },
                ) {
                    Ok(seeked) => time_base.map(|tb| ts_secs(tb, seeked.actual_ts)).unwrap_or(target),
                    Err(_) => {
                        let here = self.snapshot().position_secs;
                        if started && target < here {
                            // Cannot go back in this container: reload from the start and skip.
                            self.load(track.clone(), target);
                            return Ok(());
                        }
                        skip_until = time_base.map(|tb| tb.calc_timestamp(Time::from(target)));
                        target
                    }
                };
                decoder.reset();
                if let Some(rs) = resampler.as_mut() {
                    rs.reset();
                }
                {
                    let mut inner = self.inner.lock().unwrap();
                    if token == self.load_token.load(Ordering::Acquire) {
                        inner.base_secs = base;
                        self.emit_position(&inner);
                        if started && inner.status == PlayerStatus::Playing {
                            self.audio.fade_in();
                        }
                    }
                }
            }

            // ---- next packet --------------------------------------------------------
            let packet = match format.next_packet() {
                Ok(p) => Some(p),
                Err(SymphoniaError::IoError(e)) if e.kind() == IoErrorKind::UnexpectedEof => None,
                Err(SymphoniaError::ResetRequired) => {
                    decoder.reset();
                    continue;
                }
                Err(e) => {
                    if let Some(msg) = handle.and_then(|h| h.take_error()) {
                        return Err(msg);
                    }
                    return Err(format!("Error reading an audio packet: {e}"));
                }
            };
            let decoded = if let Some(packet) = packet {
                if packet.track_id() != track_id { continue; }
                if let Some(until) = skip_until {
                    if packet.ts() + packet.dur() < until { continue; }
                    skip_until = None;
                }
                match decoder.decode(&packet) {
                    Ok(d) => Some(d),
                    Err(SymphoniaError::DecodeError(_)) => continue,
                    Err(SymphoniaError::IoError(e)) if e.kind() == IoErrorKind::UnexpectedEof => None,
                    Err(e) => return Err(format!("Decode error: {e}")),
                }
            } else { None };
            let Some(decoded) = decoded else {
                if joining {
                    if lead.is_empty() { return Err("No audio samples".into()); }
                    if !self.join_track(track, duration, token, &lead, fade.min(lead.len() / 4))? { return Ok(()); }
                    joining = false;
                    started = true;
                }
                if self.prepare_next(token) { return Ok(()); }
                match self.drain(token) {
                    Drain::Finished => break,
                    Drain::Seek => continue,
                    Drain::Stale => return Ok(()),
                }
            };

            if sample_buffer.is_none() {
                source_channels = decoded.spec().channels.count();
                resampler = Some(StreamResampler::new(decoded.spec().rate, output_rate));
                sample_buffer =
                    Some(SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec()));
            }
            let sbuf = sample_buffer.as_mut().unwrap();
            sbuf.copy_interleaved_ref(decoded);
            out.clear();
            resampler.as_mut().unwrap().process(sbuf.samples(), source_channels, &mut out);

            leveler.process(&mut out, output_rate, self.normalize.load(Ordering::Relaxed));
            if joining {
                lead.extend_from_slice(&out);
                if lead.len() < 2 * (fade + output_rate as usize / 10) { continue; }
                if !self.join_track(track, duration, token, &lead, fade)? { return Ok(()); }
                joining = false;
                started = true;
                continue;
            }

            // First audio decoded: flip to Playing and fade in.
            if !started {
                started = true;
                self.playing.store(true, Ordering::Release);
                let mut inner = self.inner.lock().unwrap();
                if token == self.load_token.load(Ordering::Acquire) {
                    inner.status = PlayerStatus::Playing;
                    inner.message = None;
                    self.audio.fade_in();
                    self.emit_state(&inner);
                    self.emit_position(&inner);
                }
            }

            // Push into the ring, waiting while it is full (back-pressure).
            match self.push_with_backpressure(&out, token) {
                Push::Done => {}
                Push::Seek => {} // the seek is taken at the top of the loop
                Push::Stale => {
                    if let Some(h) = handle {
                        h.cancel();
                    }
                    return Ok(());
                }
            }
        }

        // End of track (the ring has drained).
        self.finish_track(token);
        Ok(())
    }

    /// Fades the output to silence, then empties the ring and restarts the frame clock.
    /// Worker threads only: it sleeps for the length of the fade.
    fn fade_and_flush(&self) {
        self.audio.fade_out();
        thread::sleep(Duration::from_millis(FADE_MS));
        self.audio.flush();
    }

    fn take_seek(&self) -> Option<f64> {
        self.seek_req.lock().ok().and_then(|mut s| s.take())
    }

    fn seek_pending(&self) -> bool {
        self.seek_req.lock().map(|s| s.is_some()).unwrap_or(false)
    }

    /// Pushes samples into the ring buffer, sleeping while it is full.
    fn push_with_backpressure(self: &Arc<Self>, mut samples: &[f32], token: u64) -> Push {
        while !samples.is_empty() {
            if token != self.load_token.load(Ordering::Acquire) {
                return Push::Stale;
            }
            if self.seek_pending() {
                return Push::Seek;
            }
            let written = self.audio.push(samples);
            if written == 0 {
                thread::sleep(Duration::from_millis(5));
                continue;
            }
            samples = &samples[written..];
        }
        Push::Done
    }

    pub fn audio_options(&self, fade_ms: u64, normalize: bool) {
        self.fade_ms.store(fade_ms.min(1500), Ordering::Relaxed);
        self.normalize.store(normalize, Ordering::Relaxed);
    }

    // Use the outgoing ring's remaining playback time to open and decode the next source.
    fn prepare_next(self: &Arc<Self>, token: u64) -> bool {
        let next = {
            let inner = self.inner.lock().unwrap();
            if token != self.load_token.load(Ordering::Acquire) || self.seek_pending() {
                return false;
            }
            let Some(next) = inner.queue.successor().cloned() else { return false };
            self.decoding.store(0, Ordering::Release);
            next
        };
        let engine = Arc::clone(self);
        thread::spawn(move || {
            if let Err(message) = engine.decode_successor(&next, token) {
                if token != engine.load_token.load(Ordering::Acquire) { return; }
                if engine.decoding.load(Ordering::Acquire) == token {
                    engine.fail(token, message);
                } else {
                    // Queue edited or preloading failed. Retain the old tail and retry normally.
                    match engine.drain(token) {
                        Drain::Finished => engine.finish_track(token),
                        Drain::Seek => {
                            if let Some(target) = engine.take_seek() { engine.seek(target); }
                        }
                        Drain::Stale => {}
                    }
                }
            }
        });
        true
    }

    fn decode_successor(self: &Arc<Self>, track: &Track, token: u64) -> Result<(), String> {
        let mut hint = Hint::new();
        let (source, handle) = if let Some(path) = track.local_path() {
            if let Some(ext) = std::path::Path::new(path).extension().and_then(|e| e.to_str()) {
                hint.with_extension(ext);
            }
            let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
            (MediaSourceStream::new(Box::new(file), Default::default()), None)
        } else {
            let url = ytdlp::resolve_stream_url(&track.id, false).map_err(|e| e.to_string())?;
            if token != self.load_token.load(Ordering::Acquire) { return Ok(()); }
            hint.with_extension(ytdlp::extension_from_url(&url));
            let (source, handle) = StreamSource::start(&url).map_err(|e| e.to_string())?;
            (MediaSourceStream::new(Box::new(source), Default::default()), Some(handle))
        };
        self.decode_stream(source, hint, handle.as_ref(), track, 0.0, token, true)
    }

    fn join_track(self: &Arc<Self>, track: &Track, duration: f64, token: u64,
                  samples: &[f32], fade: usize) -> Result<bool, String> {
        let rate = self.audio.output_rate() as usize;
        let overlap = fade.min(samples.len()/2);
        let consumed = loop {
            let mut inner = self.inner.lock().unwrap();
            if token != self.load_token.load(Ordering::Acquire) { return Ok(false); }
            if inner.queue.successor() != Some(track) || self.seek_pending() {
                return Err("Playback changed".into());
            }
            if inner.status == PlayerStatus::Playing &&
                self.audio.ring_available() <= 2 * (overlap + rate/20) {
                let (written, delay) = self.audio.join(samples, overlap);
                inner.queue.end_of_track();
                inner.base_secs = -(delay as f64 / rate as f64);
                inner.duration_secs = duration;
                self.decoding.store(token, Ordering::Release);
                self.emit_queue(&inner);
                self.emit_state(&inner);
                self.emit_position(&inner);
                break written;
            }
            drop(inner);
            thread::sleep(Duration::from_millis(5));
        };
        self.prefetch_next();
        Ok(!matches!(self.push_with_backpressure(&samples[consumed..], token), Push::Stale))
    }

    /// At EOF: waits for the ring to drain (held while paused). A seek resumes decoding.
    fn drain(&self, token: u64) -> Drain {
        loop {
            if token != self.load_token.load(Ordering::Acquire) {
                return Drain::Stale;
            }
            if self.seek_pending() {
                return Drain::Seek;
            }
            if self.audio.ring_available() == 0 {
                return Drain::Finished;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Fires the end-of-track transition (repeat / advance / idle).
    fn finish_track(self: &Arc<Self>, token: u64) {
        let _ = self.decoding.compare_exchange(token, 0, Ordering::AcqRel, Ordering::Acquire);
        if token != self.load_token.load(Ordering::Acquire) {
            return;
        }
        let transition = {
            let mut inner = self.inner.lock().unwrap();
            inner.base_secs = inner.duration_secs;
            self.audio.flush();
            self.emit_position(&inner);
            let t = inner.queue.end_of_track();
            self.emit_queue(&inner);
            t
        };
        self.apply(transition);
    }

    // ---- public commands ----------------------------------------------------------------

    pub fn play(self: &Arc<Self>, track: Track) {
        let transition = {
            let mut inner = self.inner.lock().unwrap();
            let t = inner.queue.play(track);
            self.emit_queue(&inner);
            t
        };
        self.apply(transition);
    }

    pub fn play_collection(self: &Arc<Self>, tracks: &[Track], index: usize) {
        let transition = {
            let mut inner = self.inner.lock().unwrap();
            let transition = inner.queue.play_collection(tracks, index);
            self.emit_queue(&inner);
            transition
        };
        self.apply(transition);
    }

    pub fn enqueue(self: &Arc<Self>, track: Track) {
        let (transition, _) = {
            let mut inner = self.inner.lock().unwrap();
            let is_idle = inner.status == PlayerStatus::Idle;
            let t = inner.queue.enqueue(track, is_idle);
            self.emit_queue(&inner);
            (t, ())
        };
        self.apply(transition);
    }

    pub fn next(self: &Arc<Self>) {
        let transition = {
            let mut inner = self.inner.lock().unwrap();
            let t = inner.queue.next();
            self.emit_queue(&inner);
            t
        };
        self.apply(transition);
    }

    pub fn previous(self: &Arc<Self>) {
        let transition = {
            let mut inner = self.inner.lock().unwrap();
            let pos = self.current_position(&inner);
            let t = inner.queue.previous(pos);
            self.emit_queue(&inner);
            t
        };
        self.apply(transition);
    }

    pub fn pause(self: &Arc<Self>) {
        let mut inner = self.inner.lock().unwrap();
        if inner.status != PlayerStatus::Playing {
            return;
        }
        // The callback fades out, then stops consuming: audio and clock hold in place.
        self.audio.set_paused(true);
        inner.status = PlayerStatus::Paused;
        self.emit_state(&inner);
        self.emit_position(&inner);
        self.emitter.level(&LevelEvent { level: 0.0 });
    }

    pub fn restore(&self, session: crate::session::Session) {
        let mut inner = self.inner.lock().unwrap();
        inner.queue.current = session.current;
        inner.queue.upcoming = session.upcoming;
        inner.queue.history = session.history;
        inner.queue.repeat = session.repeat;
        if let Some(track) = inner.queue.current.as_ref() {
            inner.duration_secs = track.duration_secs.unwrap_or_default() as f64;
            inner.base_secs = session.position.max(0.0);
            inner.status = PlayerStatus::Paused;
        }
    }

    pub fn edit_upcoming(&self, edit: impl FnOnce(&mut Vec<Track>)) {
        let mut inner = self.inner.lock().unwrap();
        edit(&mut inner.queue.upcoming);
        self.emit_queue(&inner);
    }

    pub fn resume(self: &Arc<Self>) {
        let mut inner = self.inner.lock().unwrap();
        if inner.status != PlayerStatus::Paused {
            return;
        }
        if self.load_token.load(Ordering::Acquire) == 0 {
            if let Some(track) = inner.queue.current.clone() {
                let start = inner.base_secs;
                drop(inner);
                self.load(track, start);
                return;
            }
        }
        self.audio.set_paused(false);
        inner.status = PlayerStatus::Playing;
        self.emit_state(&inner);
        self.emit_position(&inner);
    }

    pub fn seek(self: &Arc<Self>, secs: f64) {
        // Keep the selected track and decoder generation consistent at a handoff.
        let inner = self.inner.lock().unwrap();
        let Some(track) = inner.queue.current.clone() else { return };
        let target = secs.max(0.0);
        let live = self.decoding.load(Ordering::Acquire);
        if live != 0 && live == self.load_token.load(Ordering::Acquire) {
            // The live decode loop seeks in place: no re-download, no loading state.
            if let Ok(mut s) = self.seek_req.lock() {
                *s = Some(target);
            }
        } else {
            drop(inner);
            self.load(track, target);
        }
    }

    pub fn set_volume(&self, volume: f32) {
        self.audio.set_volume(volume);
    }

    pub fn spectrum(&self) -> [f32; 12] {
        self.audio.spectrum()
    }

    pub fn level(&self) -> f32 {
        self.audio.level()
    }

    pub fn set_queue(self: &Arc<Self>, tracks: Vec<Track>) {
        let inner_snapshot = {
            let mut inner = self.inner.lock().unwrap();
            inner.queue.set_queue(tracks);
            self.emit_queue(&inner);
        };
        let _ = inner_snapshot;
    }

    pub fn remove_upcoming(&self, index: usize) -> Option<Track> {
        let mut inner = self.inner.lock().unwrap();
        let removed = inner.queue.remove_upcoming(index);
        if removed.is_some() {
            self.emit_queue(&inner);
        }
        removed
    }

    pub fn clear_upcoming(&self) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let cleared = inner.queue.clear_upcoming();
        if cleared {
            self.emit_queue(&inner);
        }
        cleared
    }

    pub fn set_repeat(&self, mode: RepeatMode) {
        let mut inner = self.inner.lock().unwrap();
        inner.queue.set_repeat(mode);
    }

    pub fn repeat(&self) -> RepeatMode {
        self.inner.lock().unwrap().queue.repeat
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        let inner = self.inner.lock().unwrap();
        PlayerSnapshot {
            status: inner.status,
            track: inner.queue.current.clone(),
            message: inner.message.clone(),
            position_secs: self.current_position(&inner),
            duration_secs: inner.duration_secs,
            upcoming: inner.queue.upcoming.clone(),
            history: inner.queue.history.clone(),
            repeat: inner.queue.repeat,
        }
    }

    /// Lyrics lookup (blocking, runs on a command thread).
    pub fn get_lyrics(&self, track: &Track) -> Result<Option<LyricsPayload>, IpcError> {
        Ok(lyrics::fetch_lyrics(track))
    }
}

#[cfg(test)]
mod tests;
