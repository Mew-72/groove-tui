//! Core TUI state, event definitions, backend actions, and the dirty-flag event loop.

mod visual;
mod google;
pub mod input;
pub mod text_input;
pub mod theme;
pub mod ui;

pub use text_input::TextInput;

use std::io::{self, Stdout};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::KeyEvent;
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use groove_lib::errors::IpcError;
use groove_lib::feed::{self, discovery::Hit};
use groove_lib::library::{Library, LibraryStore, Playlist, PlaylistKind};
use groove_lib::local;
use groove_lib::lrc::{self, LrcLine};
use groove_lib::player::PlayerEngine;
use groove_lib::types::{
    FeedAlbum, LyricsPayload, PlayerErrorEvent, PlayerStateEvent, PlayerStatus, PositionEvent,
    QueueEvent, RepeatMode, Track,
};
use groove_lib::ytdlp;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

const TOAST_DURATION: Duration = Duration::from_secs(3);

/// Top-level navigation tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Home,
    Search,
    Library,
    Queue,
    Lyrics,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Home, Tab::Search, Tab::Library, Tab::Queue, Tab::Lyrics];

    pub fn index(self) -> usize {
        match self {
            Tab::Home => 0,
            Tab::Search => 1,
            Tab::Library => 2,
            Tab::Queue => 3,
            Tab::Lyrics => 4,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Tab::Home => "Home",
            Tab::Search => "Search",
            Tab::Library => "Library",
            Tab::Queue => "Queue",
            Tab::Lyrics => "Lyrics",
        }
    }

    pub fn next(self) -> Tab {
        Tab::from_index((self.index() + 1) % Tab::ALL.len()).unwrap_or(Tab::Home)
    }

    pub fn prev(self) -> Tab {
        Tab::from_index((self.index() + Tab::ALL.len() - 1) % Tab::ALL.len()).unwrap_or(Tab::Home)
    }

    pub fn from_index(index: usize) -> Option<Tab> {
        Tab::ALL.get(index).copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomePane {
    Charts,
    NewReleases,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryPane {
    Sidebar,
    Tracks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueuePane {
    Upcoming,
    History,
}

pub enum LyricsState {
    Idle,
    Loading,
    Loaded {
        lines: Vec<LrcLine>,
        plain: Vec<String>,
        synced: bool,
        source: Option<String>,
        offset_ms: i64,
    },
    Empty {
        source: Option<String>,
    },
}

#[derive(Clone, Debug)]
pub enum PromptKind {
    GoogleClient,
    SaveGoogle,
    NewPlaylist,
    SaveAlbum,
    RenamePlaylist { id: String },
    SaveQueueAsPlaylist,
    AddLocalFolder,
}

#[derive(Clone, Debug)]
pub enum Modal {
    Google,
    ConfirmDisconnect,
    None,
    Help,
    AddToPlaylist { track: Track, selected: usize },
    LocalFolders { selected: usize },
    Prompt { kind: PromptKind, input: TextInput },
}

/// All events delivered to the UI loop.
pub enum AppEvent {
    Google(groove_lib::google::Snapshot, Option<String>),
    Art(String, image::RgbImage),
    ArtUnavailable(String),
    State(PlayerStateEvent),
    Position(PositionEvent),
    Error(PlayerErrorEvent),
    Status(String),
    Queue(QueueEvent),
    Library(Library),
    LocalScanned {
        tracks: Vec<Track>,
        folder_count: usize,
    },
    ChartsLoaded(Result<Vec<Track>, IpcError>),
    NewReleasesLoaded(Result<Vec<FeedAlbum>, IpcError>),
    AlbumLoaded {
        album: FeedAlbum,
        result: Result<Vec<Track>, IpcError>,
    },
    SearchDone {
        query: String,
        result: Result<Vec<Hit>, String>,
    },
    PlaylistLoaded {
        result: Result<(String, Vec<Track>), String>,
    },
    RadioLoaded {
        seed: Track,
        request_id: u64,
        result: Result<Vec<Track>, IpcError>,
    },
    LyricsLoaded {
        track_id: String,
        result: Option<LyricsPayload>,
    },
    Key(KeyEvent),
    Resize,
}

/// Entire TUI application state.
pub struct App {
    pub engine: Arc<PlayerEngine>,
    pub library: Arc<LibraryStore>,
    pub tx: Sender<AppEvent>,

    // Playback mirror
    pub status: PlayerStatus,
    pub status_message: Option<String>,
    pub current_track: Option<Track>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub upcoming: Vec<Track>,
    pub history: Vec<Track>,
    pub repeat: RepeatMode,
    pub visual: bool,
    art: visual::Cover,
    art_colors: visual::Colors,
    pub fade_ms: u64,
    pub normalize: bool,
    pub shuffle: bool,
    pub volume: f32,
    pub level: f32,

    // Library mirror
    pub google: groove_lib::google::Snapshot,
    pub google_error: Option<String>,
    pub google_busy: Option<&'static str>,
    pub lib: Library,
    pub local_tracks: Vec<Track>,
    pub local_scanning: bool,

    // Global UI state
    pub tab: Tab,
    pub should_quit: bool,
    pub dirty: bool,
    pub modal: Modal,
    pub toast: Option<(String, bool, Instant)>,

    // Home state
    pub home_pane: HomePane,
    pub charts: Vec<Track>,
    pub charts_loading: bool,
    pub charts_error: Option<String>,
    pub charts_selected: usize,
    pub releases: Vec<FeedAlbum>,
    pub releases_loading: bool,
    pub releases_error: Option<String>,
    pub releases_selected: usize,
    pub album_view: Option<(FeedAlbum, Vec<Track>)>,
    pub album_loading: bool,
    pub album_selected: usize,
    pub radio_loading: Option<String>,
    radio_request: u64,

    // Search state
    pub search_input: TextInput,
    pub search_focused: bool,
    pub search_results: Vec<Hit>,
    pub artist_parent: Option<(String, Vec<Hit>, usize)>,
    pub from_search: bool,
    pub search_loading: bool,
    pub search_error: Option<String>,
    pub search_selected: usize,
    pub last_search_query: String,

    // Library state
    pub lib_pane: LibraryPane,
    /// 0 = Liked, 1 = Recent, 2 = Local, 3.. = playlists[idx - 3]
    pub lib_sidebar_selected: usize,
    pub lib_track_selected: usize,

    // Queue state
    pub queue_pane: QueuePane,
    pub upcoming_selected: usize,
    pub history_selected: usize,

    // Lyrics state
    pub lyrics: LyricsState,
    pub lyrics_scroll: usize,
    pub lyrics_requested_for: Option<String>,
}

impl App {
    pub fn new(engine: Arc<PlayerEngine>, library: Arc<LibraryStore>, tx: Sender<AppEvent>) -> Self {
        let session = groove_lib::session::Session::read();
        let default_volume = session.as_ref().map_or(0.8, |s| s.volume.clamp(0.0, 1.0));
        let shuffle = session.as_ref().is_some_and(|s| s.shuffle);
        let fade_ms = session.as_ref().map_or(0, |s| s.fade_ms.min(1500));
        let normalize = session.as_ref().is_some_and(|s| s.normalize);
        engine.audio_options(fade_ms, normalize);
        if let Some(saved) = session {
            engine.restore(saved);
        }
        let snap = engine.snapshot();
        let lib = library.snapshot();
        engine.set_volume(default_volume);

        Self {
            engine,
            library,
            tx,
            status: snap.status,
            status_message: snap.message,
            current_track: snap.track,
            position_secs: snap.position_secs,
            duration_secs: snap.duration_secs,
            upcoming: snap.upcoming,
            history: snap.history,
            repeat: snap.repeat,
            visual: false,
            art: visual::Cover::Empty,
            art_colors: Default::default(),
            fade_ms,
            normalize,
            shuffle,
            volume: default_volume,
            level: 0.0,
            google: groove_lib::google::load(),
            google_error: None,
            google_busy: None,
            lib,
            local_tracks: Vec::new(),
            local_scanning: false,
            tab: Tab::Home,
            should_quit: false,
            dirty: true,
            modal: Modal::None,
            toast: None,
            home_pane: HomePane::Charts,
            charts: Vec::new(),
            charts_loading: false,
            charts_error: None,
            charts_selected: 0,
            releases: Vec::new(),
            releases_loading: false,
            releases_error: None,
            releases_selected: 0,
            album_view: None,
            album_loading: false,
            album_selected: 0,
            radio_loading: None,
            radio_request: 0,
            search_input: TextInput::new(),
            search_focused: false,
            search_results: Vec::new(),
            artist_parent: None,
            from_search: false,
            search_loading: false,
            search_error: None,
            search_selected: 0,
            last_search_query: String::new(),
            lib_pane: LibraryPane::Sidebar,
            lib_sidebar_selected: 0,
            lib_track_selected: 0,
            queue_pane: QueuePane::Upcoming,
            upcoming_selected: 0,
            history_selected: 0,
            lyrics: LyricsState::Idle,
            lyrics_scroll: 0,
            lyrics_requested_for: None,
        }
    }

    // ---- notifications ---------------------------------------------------------------

    pub fn set_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), is_error, Instant::now() + TOAST_DURATION));
        self.dirty = true;
    }

    fn clear_expired_toast(&mut self) {
        if let Some((_, _, expires)) = &self.toast {
            if Instant::now() >= *expires {
                self.toast = None;
                self.dirty = true;
            }
        }
    }

    // ---- navigation & selection helpers ----------------------------------------------

    pub fn switch_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            if tab == Tab::Lyrics {
                self.fetch_lyrics_for_current();
            }
            self.dirty = true;
        }
    }

    pub fn sidebar_count(&self) -> usize {
        self.google_start() + self.google.collections.len()
    }

    pub fn selected_playlist(&self) -> Option<&Playlist> {
        if self.lib_sidebar_selected >= 3 {
            self.lib.playlists.get(self.lib_sidebar_selected - 3)
        } else {
            None
        }
    }

    pub fn sidebar_tracks(&self) -> Vec<Track> {
        match self.lib_sidebar_selected {
            0 => self.lib.liked.iter().map(|e| e.track.clone()).collect(),
            1 => self.lib.recent.iter().map(|e| e.track.clone()).collect(),
            2 => self.local_tracks.clone(),
            i if i >= self.google_start() => self.google_selected()
                .map(|p| p.tracks.clone()).unwrap_or_default(),
            i => self
                .lib
                .playlists
                .get(i - 3)
                .map(|p| p.tracks.clone())
                .unwrap_or_default(),
        }
    }

    /// Returns the currently highlighted track for the active tab/pane.
    pub fn selected_track(&self) -> Option<Track> {
        match self.tab {
            Tab::Home => {
                if let Some((_, tracks)) = &self.album_view {
                    tracks.get(self.album_selected).cloned()
                } else if self.home_pane == HomePane::Charts {
                    self.charts.get(self.charts_selected).cloned()
                } else {
                    None
                }
            }
            Tab::Search => self.search_results.get(self.search_selected).and_then(Hit::song).cloned(),
            Tab::Library => {
                if self.lib_pane == LibraryPane::Tracks {
                    self.sidebar_tracks().get(self.lib_track_selected).cloned()
                } else {
                    None
                }
            }
            Tab::Queue => match self.queue_pane {
                QueuePane::Upcoming => self.upcoming.get(self.upcoming_selected).cloned(),
                QueuePane::History => self.history.get(self.history_selected).cloned(),
            },
            Tab::Lyrics => self.current_track.clone(),
        }
    }

    pub fn clamp_selections(&mut self) {
        self.charts_selected = clamp_index(self.charts_selected, self.charts.len());
        self.releases_selected = clamp_index(self.releases_selected, self.releases.len());
        if let Some((_, tracks)) = &self.album_view {
            self.album_selected = clamp_index(self.album_selected, tracks.len());
        } else {
            self.album_selected = 0;
        }
        self.search_selected = clamp_index(self.search_selected, self.search_results.len());
        self.lib_sidebar_selected = clamp_index(self.lib_sidebar_selected, self.sidebar_count());
        let lib_len = self.sidebar_tracks().len();
        self.lib_track_selected = clamp_index(self.lib_track_selected, lib_len);
        self.upcoming_selected = clamp_index(self.upcoming_selected, self.upcoming.len());
        self.history_selected = clamp_index(self.history_selected, self.history.len());
        if let Modal::AddToPlaylist { selected, .. } = &mut self.modal {
            *selected = clamp_index(*selected, self.lib.playlists.len());
        }
        if let Modal::LocalFolders { selected } = &mut self.modal {
            *selected = clamp_index(*selected, self.lib.local_folders.len());
        }
    }

    // ---- backend async fetches -------------------------------------------------------

    pub fn spawn_local_scan(&mut self) {
        let folders = self.lib.local_folders.clone();
        if folders.is_empty() {
            self.local_tracks.clear();
            self.local_scanning = false;
            self.clamp_selections();
            self.dirty = true;
            return;
        }
        self.local_scanning = true;
        self.dirty = true;

        let folder_count = folders.len();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let tracks = local::scan_folders(&folders);
            let _ = tx.send(AppEvent::LocalScanned {
                tracks,
                folder_count,
            });
        });
    }

    pub fn refresh_local_files(&mut self) {
        if self.lib.local_folders.is_empty() {
            self.set_toast("No music folders added yet — press F to add one", false);
            return;
        }
        if self.local_scanning {
            self.set_toast("Already scanning local folders...", false);
            return;
        }
        self.set_toast("Refreshing local music...", false);
        self.spawn_local_scan();
    }

    pub fn spawn_playlist(&mut self, url: String) {
        self.tab = Tab::Queue;
        self.set_toast("Loading playlist...", false);
        self.dirty = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = ytdlp::fetch_playlist_tracks(&url).map_err(|e| format!("{e:#}"));
            let _ = tx.send(AppEvent::PlaylistLoaded { result });
        });
    }

    pub fn fetch_home(&mut self) {
        if self.charts_loading || self.releases_loading {
            return;
        }
        self.charts_error = None;
        self.releases_error = None;
        self.charts_loading = true;
        self.releases_loading = true;
        self.dirty = true;

        let tx_charts = self.tx.clone();
        thread::spawn(move || {
            let result = feed::charts(None);
            let _ = tx_charts.send(AppEvent::ChartsLoaded(result));
        });

        let tx_rel = self.tx.clone();
        thread::spawn(move || {
            let result = feed::new_releases();
            let _ = tx_rel.send(AppEvent::NewReleasesLoaded(result));
        });
    }

    pub fn spawn_search(&mut self, query: String) {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.artist_parent = None;
        self.run_search(trimmed, None);
    }

    pub fn run_search(&mut self, trimmed: String, artist: Option<String>) {
        self.search_results.clear();
        self.search_selected = 0;
        self.search_loading = true;
        self.search_error = None;
        self.last_search_query = trimmed.clone();
        self.search_focused = false;
        self.dirty = true;

        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = match artist { Some(id) => feed::discovery::artist(&id), None => feed::discovery::search(&trimmed) };
            let _ = tx.send(AppEvent::SearchDone {
                query: trimmed,
                result,
            });
        });
    }

    pub fn spawn_album(&mut self, album: FeedAlbum) {
        self.open_collection(album, false);
    }

    pub fn open_collection(&mut self, album: FeedAlbum, playlist: bool) {
        self.from_search = self.tab == Tab::Search;
        self.tab = Tab::Home;
        self.album_loading = true;
        self.album_view = None;
        self.album_selected = 0;
        self.dirty = true;

        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = if playlist {
                ytdlp::fetch_playlist_tracks(&format!("https://music.youtube.com/playlist?list={}", album.id))
                    .map(|(_, tracks)| tracks).map_err(|e| IpcError::new(e.to_string()))
            } else { feed::album(&album.id) };
            let _ = tx.send(AppEvent::AlbumLoaded { album, result });
        });
    }

    pub fn spawn_radio(&mut self, seed: Track) {
        if seed.is_local() {
            self.set_toast("Radio is only available for YouTube tracks", false);
            return;
        }
        if self.radio_loading.is_some() {
            self.set_toast("Radio is already loading", false);
            return;
        }
        self.radio_request += 1;
        let request_id = self.radio_request;
        self.radio_loading = Some(seed.title.clone());
        self.toast = None;
        self.dirty = true;

        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = feed::radio(&seed.id);
            let _ = tx.send(AppEvent::RadioLoaded { seed, request_id, result });
        });
    }

    pub fn fetch_lyrics_for_current(&mut self) {
        let Some(track) = self.current_track.clone() else {
            self.lyrics = LyricsState::Idle;
            self.lyrics_requested_for = None;
            self.lyrics_scroll = 0;
            self.dirty = true;
            return;
        };
        if self.lyrics_requested_for.as_deref() == Some(track.id.as_str()) {
            return;
        }
        let track_id = track.id.clone();
        self.lyrics_requested_for = Some(track_id.clone());
        self.lyrics = LyricsState::Loading;
        self.lyrics_scroll = 0;
        self.dirty = true;

        let engine = Arc::clone(&self.engine);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = engine.get_lyrics(&track).ok().flatten();
            let _ = tx.send(AppEvent::LyricsLoaded { track_id, result });
        });
    }

    // ---- playback actions ------------------------------------------------------------

    pub fn play_track(&mut self, track: Track) {
        self.engine.play(track);
        self.dirty = true;
    }

    pub fn shuffle_queue(&self) {
        use rand::seq::SliceRandom;
        self.engine.edit_upcoming(|tracks| tracks.shuffle(&mut rand::rng()));
    }

    pub fn play_selection(&mut self) {
        let collection = match self.tab {
            Tab::Home => self.album_view.as_ref()
                .map(|(_, tracks)| (tracks, self.album_selected)),
            Tab::Library if self.lib_pane == LibraryPane::Tracks => self.selected_playlist()
                .map(|playlist| &playlist.tracks)
                .or_else(|| self.google_selected().map(|p| &p.tracks))
                .map(|tracks| (tracks, self.lib_track_selected)),
            _ => None,
        };
        if let Some((tracks, index)) = collection {
            self.engine.play_collection(tracks, index);
            if self.shuffle { self.shuffle_queue(); }
        } else if let Some(track) = self.selected_track() {
            self.play_track(track);
        }
        self.dirty = true;
    }

    pub fn toggle_play_pause(&mut self) {
        match self.status {
            PlayerStatus::Playing => self.engine.pause(),
            PlayerStatus::Paused => self.engine.resume(),
            PlayerStatus::Idle | PlayerStatus::Error => {
                if self.selected_track().is_some() {
                    self.play_selection();
                } else if let Some(track) = self.current_track.clone() {
                    self.play_track(track);
                }
            }
            PlayerStatus::Loading => {}
        }
        self.dirty = true;
    }

    pub fn seek_by(&mut self, delta_secs: f64) {
        if self.current_track.is_none() {
            return;
        }
        let mut target = (self.position_secs + delta_secs).max(0.0);
        if self.duration_secs > 0.0 {
            target = target.min(self.duration_secs);
        }
        self.position_secs = target;
        self.engine.seek(target);
        self.dirty = true;
    }

    pub fn adjust_volume(&mut self, delta: f32) {
        self.volume = (self.volume + delta).clamp(0.0, 1.0);
        self.engine.set_volume(self.volume);
        let pct = (self.volume * 100.0).round() as i32;
        self.set_toast(format!("Volume {pct}%"), false);
    }

    pub fn cycle_repeat(&mut self) {
        let next = match self.repeat {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
        self.repeat = next;
        self.engine.set_repeat(next);
        let label = match next {
            RepeatMode::Off => "Off",
            RepeatMode::All => "All",
            RepeatMode::One => "One",
        };
        self.set_toast(format!("Repeat: {label}"), false);
    }

    pub fn enqueue_track(&mut self, track: Track) {
        let title = track.title.clone();
        self.engine.enqueue(track);
        self.set_toast(format!("Queued {title}"), false);
    }

    // ---- library actions -------------------------------------------------------------

    pub fn toggle_like(&mut self, track: Track) {
        let liked_now = self.lib.is_liked(&track.id);
        match self.library.set_liked(&track, !liked_now) {
            Ok(updated) => {
                self.lib = updated;
                self.clamp_selections();
                let msg = if liked_now {
                    format!("Removed {} from Liked", track.title)
                } else {
                    format!("Liked {}", track.title)
                };
                self.set_toast(msg, false);
            }
            Err(e) => self.set_toast(e.message, true),
        }
    }

    pub fn open_add_to_playlist(&mut self, track: Track) {
        self.modal = Modal::AddToPlaylist { track, selected: 0 };
        self.dirty = true;
    }

    pub fn add_track_to_selected_playlist(&mut self) {
        let (track, selected) = match &self.modal {
            Modal::AddToPlaylist { track, selected } => (track.clone(), *selected),
            _ => return,
        };
        let Some(pl) = self.lib.playlists.get(selected) else {
            self.modal = Modal::None;
            self.set_toast("No playlists yet — press n in Library", false);
            return;
        };
        let pl_id = pl.id.clone();
        let pl_name = pl.name.clone();
        match self.library.add_to_playlist(&pl_id, track.clone()) {
            Ok(updated) => {
                self.lib = updated;
                self.clamp_selections();
                self.modal = Modal::None;
                self.set_toast(format!("Added {} to {pl_name}", track.title), false);
            }
            Err(e) => {
                self.modal = Modal::None;
                self.set_toast(e.message, true);
            }
        }
    }

    pub fn open_add_local_folder(&mut self) {
        self.modal = Modal::Prompt {
            kind: PromptKind::AddLocalFolder,
            input: TextInput::new(),
        };
        self.dirty = true;
    }

    pub fn open_local_folders(&mut self) {
        self.modal = Modal::LocalFolders { selected: 0 };
        self.dirty = true;
    }

    pub fn remove_selected_local_folder(&mut self) {
        let selected = match &self.modal {
            Modal::LocalFolders { selected } => *selected,
            _ => return,
        };
        let Some(folder) = self.lib.local_folders.get(selected).cloned() else {
            return;
        };
        match self.library.remove_local_folder(&folder) {
            Ok(updated) => {
                self.lib = updated;
                self.clamp_selections();
                self.spawn_local_scan();
                self.set_toast(format!("Removed folder: {folder}"), false);
            }
            Err(e) => self.set_toast(e.message, true),
        }
    }

    pub fn confirm_prompt(&mut self) {
        let (kind, input) = match &self.modal {
            Modal::Prompt { kind, input } => (kind.clone(), input.text.clone()),
            _ => return,
        };
        self.modal = Modal::None;
        match kind {
            PromptKind::GoogleClient => {
                let path = input.trim().trim_matches('"').trim_matches('\'');
                self.google_action(google::Action::Connect(path.into()));
            }
            PromptKind::NewPlaylist | PromptKind::SaveAlbum | PromptKind::SaveGoogle => {
                let tracks = if matches!(kind, PromptKind::SaveGoogle) {
                    let Some(collection) = self.google_selected() else { return };
                    collection.tracks.clone()
                } else if matches!(kind, PromptKind::SaveAlbum) {
                    let Some((_, tracks)) = &self.album_view else { return };
                    tracks.clone()
                } else {
                    Vec::new()
                };
                match self.library.create_playlist(&input, tracks, PlaylistKind::User) {
                    Ok(updated) => {
                        self.lib = updated;
                        self.lib_sidebar_selected = 3; // newly created goes to index 0 of playlists
                        self.lib_track_selected = 0;
                        self.clamp_selections();
                        self.set_toast("Playlist created", false);
                    }
                    Err(e) => self.set_toast(e.message, true),
                }
            }
            PromptKind::RenamePlaylist { id } => {
                match self.library.rename_playlist(&id, &input) {
                    Ok(updated) => {
                        self.lib = updated;
                        self.clamp_selections();
                        self.set_toast("Playlist renamed", false);
                    }
                    Err(e) => self.set_toast(e.message, true),
                }
            }
            PromptKind::SaveQueueAsPlaylist => {
                let tracks = self.upcoming.clone();
                if tracks.is_empty() {
                    self.set_toast("Upcoming queue is empty", false);
                    return;
                }
                let count = tracks.len();
                match self.library.create_playlist(&input, tracks, PlaylistKind::Queue) {
                    Ok(updated) => {
                        self.lib = updated;
                        self.clamp_selections();
                        self.set_toast(format!("Saved {count} tracks to playlist"), false);
                    }
                    Err(e) => self.set_toast(e.message, true),
                }
            }
            PromptKind::AddLocalFolder => {
                let clean = local::normalize_folder_path(&input);
                if clean.is_empty() {
                    self.set_toast("Folder path cannot be empty", true);
                    return;
                }
                if !Path::new(&clean).is_dir() {
                    self.set_toast(format!("Folder not found: {clean}"), true);
                    return;
                }
                match self.library.add_local_folder(&clean) {
                    Ok(updated) => {
                        self.lib = updated;
                        self.tab = Tab::Library;
                        self.lib_sidebar_selected = 2;
                        self.lib_track_selected = 0;
                        self.clamp_selections();
                        self.spawn_local_scan();
                        self.set_toast("Added folder & scanning...", false);
                    }
                    Err(e) => self.set_toast(e.message, true),
                }
            }
        }
    }

    pub fn adjust_lyric_offset(&mut self, delta_ms: i64) {
        if let LyricsState::Loaded {
            synced: true,
            offset_ms,
            ..
        } = &mut self.lyrics
        {
            *offset_ms += delta_ms;
            let val = *offset_ms;
            self.set_toast(format!("Lyric offset: {val:+}ms"), false);
        }
    }

    // ---- event handling --------------------------------------------------------------

    pub fn handle_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::ArtUnavailable(id) => {
                if self.current_track.as_ref().is_some_and(|t| t.id == id) {
                    self.art = visual::Cover::Missing;
                    self.dirty = true;
                }
            }
            AppEvent::Art(id, img) => {
                if self.current_track.as_ref().is_some_and(|t| t.id == id) {
                    self.art = visual::Cover::received(img);
                    self.dirty = true;
                }
            }
            AppEvent::State(ev) => {
                let prev_id = self.current_track.as_ref().map(|t| t.id.clone());
                let next_id = ev.track.as_ref().map(|t| t.id.clone());
                self.status = ev.status;
                self.status_message = ev.message;
                self.current_track = ev.track;
                if prev_id != next_id {
                    if self.radio_loading.take().is_some() {
                        self.radio_request += 1;
                        self.set_toast("Track changed. Press g to restart radio", false);
                    }
                    self.load_art();
                    self.lyrics_requested_for = None;
                    self.lyrics_scroll = 0;
                    if self.current_track.is_none() {
                        self.lyrics = LyricsState::Idle;
                    } else if self.tab == Tab::Lyrics {
                        self.fetch_lyrics_for_current();
                    } else {
                        self.lyrics = LyricsState::Idle;
                    }
                }
                self.dirty = true;
            }
            AppEvent::Position(ev) => {
                self.position_secs = ev.position_secs;
                self.duration_secs = ev.duration_secs;
                self.dirty = true;
            }
            AppEvent::Error(ev) => {
                self.set_toast(ev.message, true);
            }
            AppEvent::Google(data, error) => self.google_done(data, error),
            AppEvent::Status(msg) => {
                let lower = msg.to_lowercase();
                let is_error = lower.contains("failed") || lower.contains("could not");
                self.set_toast(msg, is_error);
            }
            AppEvent::Queue(ev) => {
                self.upcoming = ev.upcoming;
                self.history = ev.history;
                self.clamp_selections();
                self.dirty = true;
            }
            AppEvent::Library(lib) => {
                self.lib = lib;
                self.clamp_selections();
                self.dirty = true;
            }
            AppEvent::LocalScanned {
                tracks,
                folder_count,
            } => {
                let count = tracks.len();
                self.local_tracks = tracks;
                self.local_scanning = false;
                self.clamp_selections();
                if folder_count > 0 {
                    self.set_toast(
                        format!("Loaded {count} local song(s) from {folder_count} folder(s)"),
                        false,
                    );
                }
                self.dirty = true;
            }
            AppEvent::ChartsLoaded(result) => {
                self.charts_loading = false;
                match result {
                    Ok(tracks) => {
                        self.charts = tracks;
                        self.charts_error = None;
                    }
                    Err(e) => self.charts_error = Some(e.message),
                }
                self.clamp_selections();
                self.dirty = true;
            }
            AppEvent::NewReleasesLoaded(result) => {
                self.releases_loading = false;
                match result {
                    Ok(albums) => {
                        self.releases = albums;
                        self.releases_error = None;
                    }
                    Err(e) => self.releases_error = Some(e.message),
                }
                self.clamp_selections();
                self.dirty = true;
            }
            AppEvent::AlbumLoaded { album, result } => {
                if !self.album_loading { return; }
                self.album_loading = false;
                match result {
                    Ok(tracks) => {
                        self.album_view = Some((album, tracks));
                        self.album_selected = 0;
                    }
                    Err(e) => self.set_toast(format!("Album failed: {}", e.message), true),
                }
                self.dirty = true;
            }
            AppEvent::SearchDone { query, result } => {
                if query != self.last_search_query {
                    return;
                }
                self.search_loading = false;
                match result {
                    Ok(tracks) => {
                        self.search_results = tracks;
                        self.search_error = None;
                        self.search_selected = 0;
                        if let Some(first) = self.search_results.first().and_then(Hit::song) {
                            if !first.is_local() {
                                ytdlp::prefetch_stream_url(&first.id);
                            }
                        }
                    }
                    Err(msg) => self.search_error = Some(msg),
                }
                self.dirty = true;
            }
            AppEvent::PlaylistLoaded { result } => match result {
                Ok((title, tracks)) if !tracks.is_empty() => {
                    let total = tracks.len();
                    self.engine.play_collection(&tracks, 0);
                    if self.shuffle { self.shuffle_queue(); }
                    self.dirty = true;
                    self.tab = Tab::Queue;
                    self.set_toast(format!("Playing \"{title}\" ({total} tracks)"), false);
                }
                Ok((title, _)) => {
                    self.set_toast(format!("Playlist \"{title}\" is empty"), false);
                }
                Err(msg) => {
                    self.set_toast(format!("Playlist failed: {msg}"), true);
                }
            },
            AppEvent::RadioLoaded { seed, request_id, result } => {
                if self.radio_request != request_id { return; }
                self.radio_loading = None;
                match result {
                    Ok(mut tracks) if !tracks.is_empty() => {
                        let count = tracks.len();
                        let title = seed.title.clone();
                        if matches!(self.engine.snapshot().status, PlayerStatus::Idle | PlayerStatus::Error) {
                            tracks.insert(0, seed);
                            self.engine.play_collection(&tracks, 0);
                        } else {
                            self.engine.set_queue(tracks);
                        }
                        self.set_toast(format!("Queued {count} radio tracks from {title}"), false);
                    }
                    Ok(_) => self.set_toast("No radio tracks found", false),
                    Err(e) => self.set_toast(format!("Radio failed: {}", e.message), true),
                }
            }
            AppEvent::LyricsLoaded { track_id, result } => {
                if self.lyrics_requested_for.as_deref() != Some(track_id.as_str()) {
                    return;
                }
                self.lyrics = match result {
                    Some(payload) => {
                        let source = payload.source;
                        if let Some(raw_lrc) = payload.synced_lrc.as_deref() {
                            let lines = lrc::parse_lrc(raw_lrc);
                            if !lines.is_empty() {
                                let offset_ms = lrc::parse_offset_ms(raw_lrc);
                                let plain = payload
                                    .plain
                                    .as_deref()
                                    .map(lrc::plain_lines)
                                    .unwrap_or_default();
                                LyricsState::Loaded {
                                    lines,
                                    plain,
                                    synced: true,
                                    source,
                                    offset_ms,
                                }
                            } else {
                                let plain = payload
                                    .plain
                                    .as_deref()
                                    .map(lrc::plain_lines)
                                    .unwrap_or_default();
                                if plain.is_empty() {
                                    LyricsState::Empty { source }
                                } else {
                                    LyricsState::Loaded {
                                        lines: Vec::new(),
                                        plain,
                                        synced: false,
                                        source,
                                        offset_ms: 0,
                                    }
                                }
                            }
                        } else if let Some(raw_plain) = payload.plain.as_deref() {
                            let plain = lrc::plain_lines(raw_plain);
                            if plain.is_empty() {
                                LyricsState::Empty { source }
                            } else {
                                LyricsState::Loaded {
                                    lines: Vec::new(),
                                    plain,
                                    synced: false,
                                    source,
                                    offset_ms: 0,
                                }
                            }
                        } else {
                            LyricsState::Empty { source }
                        }
                    }
                    None => LyricsState::Empty { source: None },
                };
                self.lyrics_scroll = 0;
                self.dirty = true;
            }
            AppEvent::Key(key) => input::handle_key(self, key),
            AppEvent::Resize => self.dirty = true,
        }
    }
}

pub fn clamp_index(idx: usize, len: usize) -> usize {
    if len == 0 {
        0
    } else {
        idx.min(len - 1)
    }
}

pub fn format_time(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen);
    let _ = crossterm::execute!(io::stdout(), crossterm::cursor::Show);
}

fn init_terminal() -> anyhow::Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let terminal = Terminal::new(backend)?;
    Ok(terminal)
}

/// Runs the TUI event loop with dirty-flag redrawing (0% idle CPU).
pub fn run(mut app: App, rx: Receiver<AppEvent>, stop: Arc<AtomicBool>) -> anyhow::Result<()> {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        if feed::handling_request() { return; }
        restore_terminal();
        original_hook(panic_info);
    }));

    let mut terminal = init_terminal()?;
    let run_res = (|| -> anyhow::Result<()> {
        app.fetch_home();
        if !app.lib.local_folders.is_empty() {
            app.spawn_local_scan();
        }
        app.dirty = true;

        if app.status == PlayerStatus::Playing {
            app.level = app.engine.level();
        }
        terminal.draw(|f| ui::render(f, &mut app))?;
        app.dirty = false;

        while !app.should_quit {
            // Sleep indefinitely unless a toast or visible palette needs a redraw.
            let deadline = app.toast.as_ref().map(|t| t.2)
                .into_iter().chain(app.art_colors.deadline()).min();
            let next_event = if let Some(expires) = deadline {
                match rx.recv_timeout(expires.saturating_duration_since(Instant::now())) {
                    Ok(ev) => Some(ev),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match rx.recv() {
                    Ok(ev) => Some(ev),
                    Err(_) => break,
                }
            };

            if let Some(ev) = next_event {
                app.handle_event(ev);
                // Coalesce any burst of already-queued events into a single redraw.
                while let Ok(more) = rx.try_recv() {
                    app.handle_event(more);
                    if app.should_quit {
                        break;
                    }
                }
            }

            app.clear_expired_toast();
            let animate = app.visual && app.status == PlayerStatus::Playing
                && matches!(app.modal, Modal::None)
                && matches!(app.art, visual::Cover::Ready { .. });
            app.dirty |= app.art_colors.tick(animate, Instant::now());

            if app.should_quit {
                break;
            }

            if app.dirty {
                app.level = if app.status == PlayerStatus::Playing {
                    app.engine.level()
                } else {
                    0.0
                };
                app.dirty = false;
                terminal.draw(|f| ui::render(f, &mut app))?;
            }
        }
        Ok(())
    })();

    stop.store(true, Ordering::Release);
    restore_terminal();
    let _ = terminal.show_cursor();
    let snap = app.engine.snapshot();
    let saved = groove_lib::session::Session {
        fade_ms: app.fade_ms, normalize: app.normalize,
        current: snap.track, upcoming: snap.upcoming, history: snap.history,
        position: snap.position_secs, volume: app.volume, repeat: snap.repeat, shuffle: app.shuffle,
    };
    saved.save()?;
    run_res
}
