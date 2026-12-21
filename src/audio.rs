//! The persistent audio output: ONE cpal stream created at startup, fed stereo frames at the
//! device sample rate from a ring buffer by the decoder thread. Volume comes from an atomic
//! with per-sample smoothing; ~15 ms fades are driven by a target-gain atomic. The output
//! level is computed in the callback and read by a timer thread for `player://level`.
//!
//! cpal's `Stream` is `!Send + !Sync` on Windows (WASAPI), so it is owned entirely by a
//! dedicated thread. `AudioEngine` only holds `Send + Sync` shared state (atomics + the ring),
//! which is what the player engine and worker threads touch.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// ~15 ms fade at 48 kHz expressed as a per-sample gain step.
const FADE_FRAMES: f32 = 0.015 * 48_000.0;

/// Interleaved stereo ring buffer shared between the decoder thread and the cpal callback.
struct Ring {
    buf: Vec<f32>,
    head: usize,
    len: usize,
}

impl Ring {
    fn new(capacity_frames: usize) -> Self {
        Self { buf: vec![0.0; capacity_frames * 2], head: 0, len: 0 }
    }
    fn capacity(&self) -> usize {
        self.buf.len()
    }
    fn available(&self) -> usize {
        self.len
    }
    fn free(&self) -> usize {
        self.capacity() - self.len
    }
    fn push(&mut self, samples: &[f32]) -> usize {
        let cap = self.capacity();
        let mut written = 0;
        for &s in samples {
            if self.len == cap {
                break;
            }
            let tail = (self.head + self.len) % cap;
            self.buf[tail] = s;
            self.len += 1;
            written += 1;
        }
        written
    }
    fn pop(&mut self) -> Option<f32> {
        if self.len == 0 {
            return None;
        }
        let s = self.buf[self.head];
        self.head = (self.head + 1) % self.capacity();
        self.len -= 1;
        Some(s)
    }
    fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }
}

/// Shared, `Send + Sync` state touched by the callback, the decoder thread and the engine.
struct Shared {
    ring: Mutex<Ring>,
    volume: AtomicU32,      // 0..10000
    target_gain: AtomicU32, // 0 or 10000
    level: AtomicU32,       // 0..10000
    frames_played: AtomicU64,
    /// Delay between the callback handing samples to the device and them being heard (WASAPI
    /// buffer), microseconds. Updated every callback; the player subtracts it from the position.
    latency_us: AtomicU64,
    /// While set, the callback stops consuming the ring once the fade-out reaches silence,
    /// so buffered audio and the position clock are held exactly where the user paused.
    paused: AtomicBool,
    capacity_frames: usize,
}

/// Control messages to the audio owner thread.
enum Control {
    Rebuild,
    Shutdown,
}

pub struct AudioEngine {
    shared: Arc<Shared>,
    output_rate: u32,
    output_channels: usize,
    control: Sender<Control>,
}

impl AudioEngine {
    /// Probes the default device, then spawns the owner thread that holds the cpal stream.
    pub fn new() -> Result<Self> {
        // Probe once on this thread to learn the output format / rate.
        let (output_rate, output_channels) = {
            let host = cpal::default_host();
            let device = host
                .default_output_device()
                .context("No default audio output device was found")?;
            let supported = device
                .default_output_config()
                .context("Could not query the default audio output configuration")?;
            let config: cpal::StreamConfig = supported.into();
            (config.sample_rate.0, config.channels as usize)
        };

        let shared = Self::shared(output_rate);
        let (tx, rx) = mpsc::channel::<Control>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();

        // Owner thread: builds and holds the stream, rebuilds on request.
        let owner_shared = Arc::clone(&shared);
        std::thread::spawn(move || audio_owner(owner_shared, rx, ready_tx));

        // Wait for the initial stream to come up (or report the error).
        match ready_rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => anyhow::bail!("{e}"),
            Err(_) => anyhow::bail!("audio owner thread exited before the stream started"),
        }

        Ok(Self { shared, output_rate, output_channels, control: tx })
    }

    fn shared(output_rate: u32) -> Arc<Shared> {
        let capacity_frames = (output_rate as usize * 2).max(8192);
        Arc::new(Shared {
            ring: Mutex::new(Ring::new(capacity_frames)),
            volume: AtomicU32::new(8000),
            target_gain: AtomicU32::new(10_000),
            level: AtomicU32::new(0),
            frames_played: AtomicU64::new(0),
            latency_us: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            capacity_frames,
        })
    }

    #[cfg(test)]
    pub(crate) fn offline() -> Self {
        let (control, _) = mpsc::channel();
        Self { shared: Self::shared(48000), output_rate: 48000, output_channels: 2, control }
    }

    #[cfg(test)]
    pub(crate) fn read_samples(&self, count: usize) -> Vec<f32> {
        let mut ring = self.shared.ring.lock().unwrap();
        (0..count).map_while(|_| ring.pop()).collect()
    }

    pub fn output_rate(&self) -> u32 {
        self.output_rate
    }
    pub fn output_channels(&self) -> usize {
        self.output_channels
    }
    pub fn capacity_frames(&self) -> usize {
        self.shared.capacity_frames
    }

    pub fn set_volume(&self, volume: f32) {
        self.shared.volume.store((volume.clamp(0.0, 1.0) * 10_000.0) as u32, Ordering::Relaxed);
    }
    pub fn fade_in(&self) {
        self.shared.target_gain.store(10_000, Ordering::Relaxed);
    }
    pub fn fade_out(&self) {
        self.shared.target_gain.store(0, Ordering::Relaxed);
    }
    /// Fades out, then holds the ring (nothing is consumed) until `set_paused(false)`.
    pub fn set_paused(&self, paused: bool) {
        self.shared.paused.store(paused, Ordering::Release);
        self.shared
            .target_gain
            .store(if paused { 0 } else { 10_000 }, Ordering::Relaxed);
    }
    pub fn spectrum(&self) -> [f32; 12] {
        let mut samples = [0.0; 2048];
        let count = {
            let ring = self.shared.ring.lock().unwrap();
            let count = samples.len().min(ring.len / 2);
            for (n, sample) in samples[..count].iter_mut().enumerate() {
                let i = (ring.head + 2*n) % ring.capacity();
                *sample = (ring.buf[i] + ring.buf[i+1]) * 0.5;
            }
            count
        };
        crate::spectrum::bands(&samples[..count], self.output_rate())
    }

    pub fn level(&self) -> f32 {
        self.shared.level.load(Ordering::Relaxed) as f32 / 10_000.0
    }
    pub fn reset_level(&self) {
        self.shared.level.store(0, Ordering::Relaxed);
    }
    pub fn frames_played(&self) -> u64 {
        self.shared.frames_played.load(Ordering::Relaxed)
    }
    /// Seconds between a sample leaving the ring and coming out of the speakers (0 if unknown).
    pub fn output_latency_secs(&self) -> f64 {
        self.shared.latency_us.load(Ordering::Relaxed) as f64 / 1_000_000.0
    }
    pub fn ring_free(&self) -> usize {
        self.shared.ring.lock().map(|r| r.free()).unwrap_or(0)
    }
    pub fn ring_available(&self) -> usize {
        self.shared.ring.lock().map(|r| r.available()).unwrap_or(0)
    }
    pub fn push(&self, samples: &[f32]) -> usize {
        self.shared.ring.lock().map(|mut r| r.push(samples)).unwrap_or(0)
    }
    /// Blend into the unplayed tail, then append the rest before releasing the callback.
    /// Return samples consumed from the new track and the outgoing lead in frames.
    pub fn join(&self, samples: &[f32], fade_frames: usize) -> (usize, usize) {
        let mut ring = self.shared.ring.lock().unwrap();
        let overlap = (fade_frames * 2).min(ring.len).min(samples.len());
        let lead = ring.len - overlap;
        let start = (ring.head + lead) % ring.capacity();
        crate::transition::blend(&mut ring.buf, start, &samples[..overlap]);
        let written = ring.push(&samples[overlap..]);
        self.shared.frames_played.store(0, Ordering::Relaxed);
        (overlap + written, lead / 2)
    }

    pub fn flush(&self) {
        if let Ok(mut r) = self.shared.ring.lock() {
            r.clear();
        }
        self.shared.frames_played.store(0, Ordering::Relaxed);
    }

    /// Requests a stream rebuild (e.g. after a device error).
    pub fn rebuild(&self) {
        let _ = self.control.send(Control::Rebuild);
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.control.send(Control::Shutdown);
    }
}

/// Owns the cpal stream for the process lifetime; rebuilds on request.
fn audio_owner(shared: Arc<Shared>, rx: Receiver<Control>, ready: Sender<Result<(), String>>) {
    let mut stream = match build_stream(&shared) {
        Ok(s) => {
            let _ = ready.send(Ok(()));
            Some(s)
        }
        Err(e) => {
            let _ = ready.send(Err(format!("{e:#}")));
            None
        }
    };

    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(Control::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Control::Rebuild) => {
                stream = None; // drop the old stream first
                match build_stream(&shared) {
                    Ok(s) => stream = Some(s),
                    Err(e) => eprintln!("audio: rebuild failed: {e:#}"),
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {} // keep the stream alive
        }
    }
    drop(stream);
}

/// Builds and starts a cpal output stream whose callback drains the shared ring buffer.
fn build_stream(shared: &Arc<Shared>) -> Result<cpal::Stream> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .context("No default audio output device was found")?;
    let supported = device
        .default_output_config()
        .context("Could not query the default audio output configuration")?;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let channels = config.channels as usize;

    let shared = Arc::clone(shared);
    let mut current_gain: f32 = 0.0;

    macro_rules! build {
        ($t:ty, $convert:expr) => {{
            device.build_output_stream(
                &config,
                move |output: &mut [$t], info: &cpal::OutputCallbackInfo| {
                    // playback - callback = how long this buffer waits before it is heard.
                    let ts = info.timestamp();
                    if let Some(d) = ts.playback.duration_since(&ts.callback) {
                        let us = (d.as_micros() as u64).min(1_000_000);
                        shared.latency_us.store(us, Ordering::Relaxed);
                    }
                    let vol = shared.volume.load(Ordering::Relaxed) as f32 / 10_000.0;
                    let target = shared.target_gain.load(Ordering::Relaxed) as f32 / 10_000.0;
                    let paused = shared.paused.load(Ordering::Acquire);
                    let gain_step = 1.0 / FADE_FRAMES;
                    let mut ring = shared.ring.lock().unwrap();
                    let mut sum_sq = 0.0f32;
                    let mut counted = 0usize;
                    let mut frames = 0u64;
                    let convert = $convert;
                    for frame in output.chunks_mut(channels.max(1)) {
                        let goal = target * vol;
                        if (current_gain - goal).abs() <= gain_step {
                            current_gain = goal;
                        } else if current_gain < goal {
                            current_gain += gain_step;
                        } else {
                            current_gain -= gain_step;
                        }
                        // Paused and fully faded: hold the ring so nothing is skipped.
                        let hold = paused && current_gain <= 0.0;
                        let (left, right) = if !hold && ring.available() >= 2 {
                            frames += 1;
                            let l = ring.pop().unwrap_or(0.0) * current_gain;
                            let r = ring.pop().unwrap_or(0.0) * current_gain;
                            (l, r)
                        } else {
                            (0.0, 0.0)
                        };
                        sum_sq += left * left + right * right;
                        counted += 2;
                        if channels == 1 {
                            frame[0] = convert((left + right) * 0.5);
                        } else {
                            for (ch, slot) in frame.iter_mut().enumerate() {
                                *slot = convert(match ch {
                                    0 => left,
                                    1 => right,
                                    _ => 0.0,
                                });
                            }
                        }
                    }
                    shared.frames_played.fetch_add(frames, Ordering::Relaxed);
                    if counted > 0 {
                        let rms = (sum_sq / counted as f32).sqrt();
                        let perceptual = rms.sqrt().clamp(0.0, 1.0);
                        shared.level.store((perceptual * 10_000.0) as u32, Ordering::Relaxed);
                    }
                },
                |err| eprintln!("CPAL output error: {err}"),
                None,
            )
        }};
    }

    let stream = match sample_format {
        cpal::SampleFormat::F32 => build!(f32, |v: f32| v),
        cpal::SampleFormat::I16 => build!(i16, |v: f32| (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16),
        cpal::SampleFormat::U16 => {
            build!(u16, |v: f32| (((v.clamp(-1.0, 1.0) + 1.0) * 0.5) * u16::MAX as f32) as u16)
        }
        other => anyhow::bail!("Unsupported default audio sample format: {other:?}"),
    }
    .context("Could not build the audio output stream")?;

    stream.play().context("Could not start the audio output stream")?;
    Ok(stream)
}
