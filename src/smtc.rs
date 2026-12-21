//! Windows System Media Transport Controls (SMTC) integration via the `souvlaki` crate:
//! media keys, Precision Touchpad gestures mapped to Play/Pause or Next/Previous track
//! (e.g., 4-finger tap/swipe), headset buttons, the Windows media flyout, and lock-screen controls.
//!
//! Why a dedicated hidden window thread instead of `GetConsoleWindow()`?
//! In Windows Terminal, ConPTY hosts, and VS Code terminals, `GetConsoleWindow()` returns either
//! NULL or a pseudo-console HWND owned by another process with no message pump in our process.
//! WinRT `ISystemMediaTransportControlsInterop::GetForWindow` requires a top-level HWND owned
//! by our process with an active message loop. We create an invisible `WS_OVERLAPPED` tool window
//! (`WS_EX_TOOLWINDOW`, 0x0, never shown — not `HWND_MESSAGE`) on a dedicated `"groove-smtc"`
//! thread and run `GetMessageW` there (0% idle CPU).

#![cfg(windows)]

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostMessageW,
    PostQuitMessage, RegisterClassW, TranslateMessage, MSG, WM_APP, WM_DESTROY, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

use groove_lib::player::PlayerEngine;
use groove_lib::types::{PlayerStatus, Track};

const WM_APP_UPDATE: u32 = WM_APP + 1;
const WM_APP_SHUTDOWN: u32 = WM_APP + 2;

/// Minimum wall-clock gap between position-only `set_playback` pushes.
const POSITION_THROTTLE: Duration = Duration::from_millis(1000);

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

/// Pending state written by engine emitter threads and drained on the SMTC window thread.
struct SharedState {
    pending_meta: Option<Option<MetaSnapshot>>,
    pending_playback: Option<(PlaybackSnapshot, bool)>, // (state, position_only)
    last_position_push: Instant,
}

/// Lives exclusively on the `"groove-smtc"` window thread so all `souvlaki` / WinRT calls stay
/// on the thread that created the HWND and pumps its messages.
struct SmtcContext {
    controls: MediaControls,
    shared: Arc<Mutex<SharedState>>,
    last_meta: Option<MetaSnapshot>,
    last_playback: Option<PlaybackSnapshot>,
}

thread_local! {
    static CTX: RefCell<Option<SmtcContext>> = const { RefCell::new(None) };
}

/// Handle shared with the engine emitter. Cheap to clone; updates enqueue state and wake the
/// hidden window thread via `PostMessageW`.
#[derive(Clone)]
pub struct SmtcHandle {
    hwnd: isize,
    shared: Arc<Mutex<SharedState>>,
}

/// Spawns the dedicated hidden-window SMTC thread and waits until `MediaControls` is ready.
/// Returns `None` gracefully if window creation or `MediaControls` initialization fails.
pub fn setup(engine: Arc<PlayerEngine>) -> Option<SmtcHandle> {
    let (ready_tx, ready_rx) = mpsc::sync_channel::<Option<SmtcHandle>>(1);

    let spawn = thread::Builder::new()
        .name("groove-smtc".to_string())
        .spawn(move || run_window_thread(engine, ready_tx));
    if spawn.is_err() {
        return None;
    }

    ready_rx.recv().ok().flatten()
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn run_window_thread(engine: Arc<PlayerEngine>, ready_tx: mpsc::SyncSender<Option<SmtcHandle>>) {
    let class_name = wide_null("GrooveSmtcWindow");
    let window_name = wide_null("Groove");

    let hwnd: HWND = unsafe {
        let hinstance = GetModuleHandleW(null_mut());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wnd_proc);
        wc.hInstance = hinstance;
        wc.lpszClassName = class_name.as_ptr();
        // RegisterClassW returns 0 if it already exists or failed; CreateWindowExW below validates.
        let _ = RegisterClassW(&wc);

        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            window_name.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        )
    };

    if hwnd.is_null() {
        let _ = ready_tx.send(None);
        return;
    }

    let config = PlatformConfig {
        dbus_name: "groove",
        display_name: "Groove",
        hwnd: Some(hwnd as *mut c_void),
    };

    let mut controls = match MediaControls::new(config) {
        Ok(c) => c,
        Err(_) => {
            unsafe { DestroyWindow(hwnd) };
            let _ = ready_tx.send(None);
            return;
        }
    };

    let engine_for_events = Arc::clone(&engine);
    if controls
        .attach(move |event: MediaControlEvent| {
            handle_event(&engine_for_events, event);
        })
        .is_err()
    {
        unsafe { DestroyWindow(hwnd) };
        let _ = ready_tx.send(None);
        return;
    }

    let shared = Arc::new(Mutex::new(SharedState {
        pending_meta: None,
        pending_playback: None,
        last_position_push: Instant::now() - POSITION_THROTTLE,
    }));

    CTX.with(|slot| {
        *slot.borrow_mut() = Some(SmtcContext {
            controls,
            shared: Arc::clone(&shared),
            last_meta: None,
            last_playback: None,
        });
    });

    let _ = ready_tx.send(Some(SmtcHandle {
        hwnd: hwnd as isize,
        shared,
    }));

    // Blocking Win32 message loop (0% CPU while idle).
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    CTX.with(|slot| {
        slot.borrow_mut().take();
    });
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_APP_UPDATE => {
            flush_pending();
            0
        }
        WM_APP_SHUTDOWN => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn flush_pending() {
    CTX.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let Some(ctx) = borrow.as_mut() else { return };

        let (meta_update, playback_update) = {
            let Ok(mut shared) = ctx.shared.lock() else { return };
            let meta = shared.pending_meta.take();
            let pb = shared.pending_playback.take().and_then(|(state, pos_only)| {
                if pos_only && shared.last_position_push.elapsed() < POSITION_THROTTLE {
                    None
                } else {
                    Some(state)
                }
            });
            if pb.is_some() {
                shared.last_position_push = Instant::now();
            }
            (meta, pb)
        };

        if let Some(meta_opt) = meta_update {
            if ctx.last_meta != meta_opt {
                if let Some(meta) = &meta_opt {
                    let md = MediaMetadata {
                        title: Some(meta.title.as_str()),
                        artist: Some(meta.artist.as_str()),
                        album: meta.album.as_deref(),
                        cover_url: meta.cover_url.as_deref(),
                        duration: meta.duration,
                    };
                    let _ = ctx.controls.set_metadata(md);
                }
                ctx.last_meta = meta_opt;
            }
        }

        if let Some(playback) = playback_update {
            if ctx.last_playback.as_ref() != Some(&playback) {
                let pb = match &playback {
                    PlaybackSnapshot::Stopped => MediaPlayback::Stopped,
                    PlaybackSnapshot::Playing { position } => MediaPlayback::Playing {
                        progress: Some(MediaPosition(*position)),
                    },
                    PlaybackSnapshot::Paused { position } => MediaPlayback::Paused {
                        progress: Some(MediaPosition(*position)),
                    },
                };
                let _ = ctx.controls.set_playback(pb);
                ctx.last_playback = Some(playback);
            }
        }
    });
}

/// Maps a souvlaki media-control event onto an engine command.
fn handle_event(engine: &Arc<PlayerEngine>, event: MediaControlEvent) {
    match event {
        MediaControlEvent::Play => engine.resume(),
        MediaControlEvent::Pause => engine.pause(),
        MediaControlEvent::Toggle => {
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
        _ => {}
    }
}

impl SmtcHandle {
    /// Publishes metadata for the current track (or clears it when there is none) and the
    /// playback state.
    pub fn update(&self, track: Option<&Track>, status: PlayerStatus, position_secs: f64) {
        let meta = track.map(MetaSnapshot::from_track);
        let playback = playback_from(status, position_secs);
        if let Ok(mut shared) = self.shared.lock() {
            shared.pending_meta = Some(meta);
            shared.pending_playback = Some((playback, false));
        }
        unsafe {
            let _ = PostMessageW(self.hwnd as HWND, WM_APP_UPDATE, 0, 0);
        }
    }

    /// Publishes a position-only playback update (throttled to 1 Hz on the SMTC thread).
    pub fn update_position(&self, status: PlayerStatus, position_secs: f64) {
        let playback = playback_from(status, position_secs);
        if let Ok(mut shared) = self.shared.lock() {
            if shared.last_position_push.elapsed() < POSITION_THROTTLE {
                return;
            }
            shared.pending_playback = Some((playback, true));
        }
        unsafe {
            let _ = PostMessageW(self.hwnd as HWND, WM_APP_UPDATE, 0, 0);
        }
    }

    /// Cleanly destroys the hidden SMTC window and exits its message-loop thread.
    pub fn shutdown(&self) {
        unsafe {
            let _ = PostMessageW(self.hwnd as HWND, WM_APP_SHUTDOWN, 0, 0);
        }
    }
}

fn playback_from(status: PlayerStatus, position_secs: f64) -> PlaybackSnapshot {
    match status {
        PlayerStatus::Playing => PlaybackSnapshot::Playing {
            position: secs_to_dur(position_secs),
        },
        PlayerStatus::Paused => PlaybackSnapshot::Paused {
            position: secs_to_dur(position_secs),
        },
        _ => PlaybackSnapshot::Stopped,
    }
}

fn secs_to_dur(secs: f64) -> Duration {
    Duration::from_secs_f64(secs.max(0.0))
}
