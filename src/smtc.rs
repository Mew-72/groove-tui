//! Windows System Media Transport Controls (SMTC) integration via the `souvlaki` crate:
//! media keys, the Windows media flyout and the lock-screen controls.
//!
//! `MediaControls` on Windows needs a live HWND, so we attach to the console window via
//! `GetConsoleWindow()`. When running headless or in a host without a console HWND, [`setup`]
//! returns `None`. Incoming media-key events are delivered on souvlaki's own thread and
//! dispatched straight to the engine (which re-emits `player://*`, so the UI stays in sync).

#![cfg(windows)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};

use groove_lib::player::PlayerEngine;
use groove_lib::types::{PlayerStatus, Track};

/// A metadata snapshot ready to publish (owned strings, so it can cross threads).
#[derive(Clone, Default, PartialEq)]
struct MetaSnapshot {
    title: String,
    artist: String,
    album: Option<String>,
    cover_url: Option<String>,
    duration: Option<Duration>,
}

impl MetaSnapshot {
    fn from_track(track: &Track) -> Self {
        Self {
            title: track.title.clone(),
            artist: track.artists.clone(),
            album: None,
            cover_url: track.cover_url.clone(),
            duration: track.duration_secs.map(|d| Duration::from_secs(d as u64)),
        }
    }
}

/// A playback snapshot ready to publish.
#[derive(Clone, PartialEq)]
enum PlaybackSnapshot {
    Stopped,
    Playing { position: Duration },
    Paused { position: Duration },
}

/// Owns the OS media controls plus the last-published state so we only push real changes.
struct Smtc {
    controls: MediaControls,
    last_meta: Option<MetaSnapshot>,
    last_playback: Option<PlaybackSnapshot>,
    /// Coarse throttle for position-only updates (SMTC need not be driven at timer rate).
    last_position_push: std::time::Instant,
}

/// Handle shared with the engine emitter. Cheap to clone; updates call `souvlaki` directly
/// under the mutex.
#[derive(Clone)]
pub struct SmtcHandle {
    inner: Arc<Mutex<Smtc>>,
}

/// Minimum wall-clock gap between position-only `set_playback` pushes.
const POSITION_THROTTLE: Duration = Duration::from_millis(1000);

/// Creates the media controls bound to the console window's HWND and attaches the key handler.
/// Returns `None` cleanly if there is no console HWND (headless / redirected / unsupported host)
/// or if `MediaControls` cannot be initialized.
pub fn setup(engine: Arc<PlayerEngine>) -> Option<SmtcHandle> {
    let hwnd = unsafe { windows_sys::Win32::System::Console::GetConsoleWindow() };
    if hwnd.is_null() {
        return None;
    }
    let hwnd = hwnd as *mut std::ffi::c_void;

    let config = PlatformConfig {
        dbus_name: "groove",
        display_name: "Groove",
        hwnd: Some(hwnd),
    };

    let mut controls = match MediaControls::new(config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("smtc: could not create media controls: {e:?}");
            return None;
        }
    };

    // Dispatch OS media-key / flyout events to the engine. The engine re-emits player://*,
    // so the UI updates from these just like from an in-app key press.
    let engine_for_events = Arc::clone(&engine);
    if let Err(e) = controls.attach(move |event: MediaControlEvent| {
        handle_event(&engine_for_events, event);
    }) {
        eprintln!("smtc: could not attach event handler: {e:?}");
        return None;
    }

    let inner = Arc::new(Mutex::new(Smtc {
        controls,
        last_meta: None,
        last_playback: None,
        last_position_push: std::time::Instant::now() - POSITION_THROTTLE,
    }));

    Some(SmtcHandle { inner })
}

/// Maps a souvlaki media-control event onto an engine command.
fn handle_event(engine: &Arc<PlayerEngine>, event: MediaControlEvent) {
    match event {
        MediaControlEvent::Play => engine.resume(),
        MediaControlEvent::Pause => engine.pause(),
        MediaControlEvent::Toggle => {
            // Toggle based on current status.
            if engine.snapshot().status == PlayerStatus::Playing {
                engine.pause();
            } else {
                engine.resume();
            }
        }
        MediaControlEvent::Next => engine.next(),
        MediaControlEvent::Previous => engine.previous(),
        MediaControlEvent::Stop => engine.pause(),
        MediaControlEvent::SetPosition(MediaPosition(pos)) => engine.seek(pos.as_secs_f64()),
        MediaControlEvent::SeekBy(direction, dur) => {
            let here = engine.snapshot().position_secs;
            let delta = dur.as_secs_f64();
            let target = match direction {
                souvlaki::SeekDirection::Forward => here + delta,
                souvlaki::SeekDirection::Backward => here - delta,
            };
            engine.seek(target.max(0.0));
        }
        MediaControlEvent::Seek(direction) => {
            let here = engine.snapshot().position_secs;
            let step = 5.0;
            let target = match direction {
                souvlaki::SeekDirection::Forward => here + step,
                souvlaki::SeekDirection::Backward => here - step,
            };
            engine.seek(target.max(0.0));
        }
        _ => {} // SetVolume/SetShuffle/OpenUri/Raise/Quit: not mapped.
    }
}

impl SmtcHandle {
    /// Publishes the metadata for the current track (or clears it when there is none) and the
    /// playback state. Called from the engine emitter on state/queue changes.
    pub fn update(&self, track: Option<&Track>, status: PlayerStatus, position_secs: f64) {
        let meta = track.map(MetaSnapshot::from_track);
        let playback = match status {
            PlayerStatus::Playing => {
                PlaybackSnapshot::Playing { position: secs_to_dur(position_secs) }
            }
            PlayerStatus::Paused => {
                PlaybackSnapshot::Paused { position: secs_to_dur(position_secs) }
            }
            // Idle / Error / Loading all read as "not actively playing".
            _ => PlaybackSnapshot::Stopped,
        };
        self.apply(meta, playback, false);
    }

    /// Publishes a position-only playback update (throttled). Called from the position timer.
    pub fn update_position(&self, status: PlayerStatus, position_secs: f64) {
        let playback = match status {
            PlayerStatus::Playing => {
                PlaybackSnapshot::Playing { position: secs_to_dur(position_secs) }
            }
            PlayerStatus::Paused => {
                PlaybackSnapshot::Paused { position: secs_to_dur(position_secs) }
            }
            _ => PlaybackSnapshot::Stopped,
        };
        self.apply(None, playback, true);
    }

    /// Applies the update directly under the mutex.
    fn apply(&self, meta: Option<MetaSnapshot>, playback: PlaybackSnapshot, position_only: bool) {
        let Ok(mut smtc) = self.inner.lock() else { return };

        // Position-only pushes are throttled so we do not hammer SMTC at timer rate.
        if position_only && smtc.last_position_push.elapsed() < POSITION_THROTTLE {
            return;
        }

        if let Some(meta) = meta {
            if smtc.last_meta.as_ref() != Some(&meta) {
                let md = MediaMetadata {
                    title: Some(meta.title.as_str()),
                    artist: Some(meta.artist.as_str()),
                    album: meta.album.as_deref(),
                    cover_url: meta.cover_url.as_deref(),
                    duration: meta.duration,
                };
                let _ = smtc.controls.set_metadata(md);
                smtc.last_meta = Some(meta);
            }
        }

        if smtc.last_playback.as_ref() != Some(&playback) {
            let pb = match &playback {
                PlaybackSnapshot::Stopped => MediaPlayback::Stopped,
                PlaybackSnapshot::Playing { position } => {
                    MediaPlayback::Playing { progress: Some(MediaPosition(*position)) }
                }
                PlaybackSnapshot::Paused { position } => {
                    MediaPlayback::Paused { progress: Some(MediaPosition(*position)) }
                }
            };
            let _ = smtc.controls.set_playback(pb);
            smtc.last_playback = Some(playback);
            smtc.last_position_push = std::time::Instant::now();
        }
    }
}

fn secs_to_dur(secs: f64) -> Duration {
    Duration::from_secs_f64(secs.max(0.0))
}
