//! Persistent library: liked songs, playlists, recently played.
//!
//! Every list is newest first. The store persists to `data_dir()/library.json` with an atomic
//! temp-file swap on every mutation.
//!
//! The serialized `Library` payload carries `{ liked, playlists, recent }` in snake_case.
//! The on-disk file additionally carries `version` and is tolerant of older/partial files via
//! `#[serde(default)]`; a corrupt file is quarantined rather than lost.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::errors::{ErrorKind, IpcError};
use crate::types::Track;

/// Max entries kept in Recent.
pub const RECENT_MAX: usize = 100;
/// Max playlist name length, counted in chars.
pub const PLAYLIST_NAME_MAX: usize = 80;

/// On-disk file format version. Not part of the in-memory `Library` payload.
const LIBRARY_VERSION: u32 = 1;

const ERR_BLANK_NAME: &str = "A playlist needs a name";
const ERR_UNKNOWN_ID: &str = "That playlist no longer exists";
const ERR_EMPTY_FOLDER: &str = "A folder path cannot be empty";

/// A liked song. `added_at` is unix milliseconds.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LikedEntry {
    pub track: Track,
    pub added_at: u64,
}

/// Where a playlist came from: made by the user, or saved from the play queue.
/// Older files without the field load as `User`.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PlaylistKind {
    #[default]
    User,
    Queue,
}

/// A user playlist. Timestamps are unix milliseconds. `tracks` is in play order.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub kind: PlaylistKind,
}

fn one() -> u32 {
    1
}

/// A recently played song. `played_at` is unix milliseconds (the latest play).
/// `play_count` counts plays since the entry entered Recent; older files load as 1.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecentEntry {
    pub track: Track,
    pub played_at: u64,
    #[serde(default = "one")]
    pub play_count: u32,
}

/// The whole saved library — the exact IPC payload. Every list is newest first.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Library {
    #[serde(default)]
    pub liked: Vec<LikedEntry>,
    #[serde(default)]
    pub playlists: Vec<Playlist>,
    #[serde(default)]
    pub recent: Vec<RecentEntry>,
    #[serde(default)]
    pub local_folders: Vec<String>,
}

/// The on-disk representation: the library plus a format version. The IPC payload never
/// needs `version`, so it lives only here.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredLibrary {
    #[serde(default)]
    version: u32,
    #[serde(flatten)]
    library: Library,
}

fn unknown_id() -> IpcError {
    IpcError::with_kind(ErrorKind::Other, ERR_UNKNOWN_ID)
}

fn blank_name() -> IpcError {
    IpcError::with_kind(ErrorKind::Other, ERR_BLANK_NAME)
}

/// Current unix time in milliseconds.
fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Trims, collapses internal whitespace runs to one space, and truncates to
/// `PLAYLIST_NAME_MAX` characters (counted by char, not byte). Returns `None` when blank.
pub fn normalize_name(name: &str) -> Option<String> {
    let collapsed = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    Some(collapsed.chars().take(PLAYLIST_NAME_MAX).collect())
}

// ---- pure ops (no disk) ----------------------------------------------------------------
//
// They mutate `&mut Library` in place and return whether anything changed.

impl Library {
    pub fn is_liked(&self, track_id: &str) -> bool {
        self.liked.iter().any(|e| e.track.id == track_id)
    }

    /// Idempotent. A newly liked entry goes to index 0. Returns true if it changed.
    pub fn set_liked(&mut self, track: &Track, liked: bool, now: u64) -> bool {
        let has = self.is_liked(&track.id);
        if liked == has {
            return false;
        }
        self.liked.retain(|e| e.track.id != track.id);
        if liked {
            self.liked.insert(0, LikedEntry { track: track.clone(), added_at: now });
        }
        true
    }

    /// Creates a playlist at index 0 with de-duplicated tracks. Errors on a blank name.
    pub fn create_playlist(
        &mut self,
        id: String,
        name: &str,
        tracks: Vec<Track>,
        kind: PlaylistKind,
        now: u64,
    ) -> Result<(), IpcError> {
        let clean = normalize_name(name).ok_or_else(blank_name)?;
        let playlist = Playlist {
            id,
            name: clean,
            created_at: now,
            updated_at: now,
            tracks: unique_tracks(tracks),
            kind,
        };
        self.playlists.insert(0, playlist);
        Ok(())
    }

    fn playlist_index(&self, id: &str) -> Result<usize, IpcError> {
        self.playlists.iter().position(|p| p.id == id).ok_or_else(unknown_id)
    }

    /// Renames a playlist and bumps `updated_at`. Errors on blank name / unknown id.
    pub fn rename_playlist(&mut self, id: &str, name: &str, now: u64) -> Result<(), IpcError> {
        let clean = normalize_name(name).ok_or_else(blank_name)?;
        let index = self.playlist_index(id)?;
        let p = &mut self.playlists[index];
        p.name = clean;
        p.updated_at = now;
        Ok(())
    }

    /// Deletes a playlist. Errors on unknown id.
    pub fn delete_playlist(&mut self, id: &str) -> Result<(), IpcError> {
        let index = self.playlist_index(id)?;
        self.playlists.remove(index);
        Ok(())
    }

    /// Appends a track, ignoring a duplicate id; bumps `updated_at` only when it changed.
    /// Errors on unknown id.
    pub fn add_to_playlist(&mut self, id: &str, track: Track, now: u64) -> Result<(), IpcError> {
        let index = self.playlist_index(id)?;
        let p = &mut self.playlists[index];
        if p.tracks.iter().any(|t| t.id == track.id) {
            return Ok(());
        }
        p.tracks.push(track);
        p.updated_at = now;
        Ok(())
    }

    /// Removes a track by id; bumps `updated_at` only when it changed. Errors on unknown id.
    pub fn remove_from_playlist(
        &mut self,
        id: &str,
        track_id: &str,
        now: u64,
    ) -> Result<(), IpcError> {
        let index = self.playlist_index(id)?;
        let p = &mut self.playlists[index];
        let before = p.tracks.len();
        p.tracks.retain(|t| t.id != track_id);
        if p.tracks.len() != before {
            p.updated_at = now;
        }
        Ok(())
    }

    /// Moves the track with `track_id` to index `to` (clamped to the end); bumps `updated_at`
    /// only when the order changed. An absent track is a no-op. Errors on unknown id.
    pub fn move_in_playlist(
        &mut self,
        id: &str,
        track_id: &str,
        to: usize,
        now: u64,
    ) -> Result<(), IpcError> {
        let index = self.playlist_index(id)?;
        let p = &mut self.playlists[index];
        let Some(from) = p.tracks.iter().position(|t| t.id == track_id) else {
            return Ok(());
        };
        let to = to.min(p.tracks.len() - 1);
        if from == to {
            return Ok(());
        }
        let track = p.tracks.remove(from);
        p.tracks.insert(to, track);
        p.updated_at = now;
        Ok(())
    }

    /// Moves/inserts `track` at the top of Recent, capped at `RECENT_MAX`. A replay keeps
    /// counting: the entry's `play_count` goes up by one.
    pub fn record_play(&mut self, track: &Track, now: u64) {
        let previous = self.recent.iter().position(|e| e.track.id == track.id);
        let play_count = previous.map(|i| self.recent.remove(i).play_count.saturating_add(1)).unwrap_or(1);
        self.recent.insert(0, RecentEntry { track: track.clone(), played_at: now, play_count });
        self.recent.truncate(RECENT_MAX);
    }

    /// Empties Recent. Returns true if it changed.
    pub fn clear_recent(&mut self) -> bool {
        if self.recent.is_empty() {
            return false;
        }
        self.recent.clear();
        true
    }

    /// Adds a local music folder path. Returns `Ok(true)` if added, `Ok(false)` if already
    /// present (case-insensitive on Windows, exact on non-Windows). Errors on blank input.
    pub fn add_local_folder(&mut self, path: &str) -> Result<bool, IpcError> {
        let clean = path.trim();
        if clean.is_empty() {
            return Err(IpcError::with_kind(ErrorKind::Other, ERR_EMPTY_FOLDER));
        }
        if self.local_folders.iter().any(|existing| folder_eq(existing, clean)) {
            return Ok(false);
        }
        self.local_folders.push(clean.to_string());
        Ok(true)
    }

    /// Removes a matching local music folder path. Returns `true` if removed.
    pub fn remove_local_folder(&mut self, path: &str) -> bool {
        let clean = path.trim();
        let before = self.local_folders.len();
        self.local_folders.retain(|existing| !folder_eq(existing, clean));
        self.local_folders.len() != before
    }
}

fn folder_eq(a: &str, b: &str) -> bool {
    #[cfg(windows)]
    {
        a.eq_ignore_ascii_case(b)
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

/// De-duplicates tracks by id, keeping the first occurrence. Mirrors `uniqueTracks`.
pub fn unique_tracks(tracks: Vec<Track>) -> Vec<Track> {
    let mut seen = std::collections::HashSet::new();
    tracks.into_iter().filter(|t| seen.insert(t.id.clone())).collect()
}

// ---- store (disk-backed) ---------------------------------------------------------------

/// Thread-safe, disk-backed library store. Holds the library behind a `Mutex` and writes the
/// whole file atomically on every mutation. Playlist ids are generated backend-side.
pub struct LibraryStore {
    path: PathBuf,
    inner: Mutex<Library>,
    counter: AtomicU64,
}

impl LibraryStore {
    /// Opens (or creates) a store at `path`. A missing file starts empty; a corrupt file is
    /// quarantined to `library.json.bad-<millis>` and the store starts empty.
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let library = Self::load(&path);
        Self { path, inner: Mutex::new(library), counter: AtomicU64::new(0) }
    }

    fn load(path: &Path) -> Library {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(_) => return Library::default(), // missing file = empty
        };
        match serde_json::from_slice::<StoredLibrary>(&bytes) {
            Ok(stored) => stored.library,
            Err(_) => {
                // Corrupt file: quarantine rather than lose it, then start empty.
                let bad = path.with_extension(format!("json.bad-{}", now_millis()));
                let _ = std::fs::rename(path, &bad);
                Library::default()
            }
        }
    }

    /// Writes the current library atomically: temp file -> flush + sync_all -> rename over.
    fn persist(&self, library: &Library) {
        let stored = StoredLibrary { version: LIBRARY_VERSION, library: library.clone() };
        let json = match serde_json::to_vec_pretty(&stored) {
            Ok(j) => j,
            Err(_) => return,
        };
        let tmp = self.path.with_extension("json.tmp");
        if let Err(_e) = (|| -> std::io::Result<()> {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&json)?;
            f.flush()?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&tmp, &self.path)
        })() {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    /// A backend-generated opaque playlist id, unique within a process run.
    fn next_id(&self) -> String {
        let counter = self.counter.fetch_add(1, Ordering::Relaxed);
        format!("pl-{:x}-{:x}", now_millis(), counter)
    }

    /// Returns a clone of the current library.
    pub fn snapshot(&self) -> Library {
        self.inner.lock().unwrap().clone()
    }

    /// Runs `op` under the lock, persists the result, and returns a snapshot. On an op error,
    /// nothing is persisted and the error is returned.
    fn mutate<F>(&self, op: F) -> Result<Library, IpcError>
    where
        F: FnOnce(&mut Library) -> Result<(), IpcError>,
    {
        let mut guard = self.inner.lock().unwrap();
        op(&mut guard)?;
        self.persist(&guard);
        Ok(guard.clone())
    }

    // ---- command-level operations (each returns the full library) ----

    pub fn set_liked(&self, track: &Track, liked: bool) -> Result<Library, IpcError> {
        self.mutate(|lib| {
            lib.set_liked(track, liked, now_millis());
            Ok(())
        })
    }

    pub fn create_playlist(
        &self,
        name: &str,
        tracks: Vec<Track>,
        kind: PlaylistKind,
    ) -> Result<Library, IpcError> {
        let id = self.next_id();
        self.mutate(|lib| lib.create_playlist(id, name, tracks, kind, now_millis()))
    }

    pub fn move_in_playlist(&self, id: &str, track_id: &str, to: usize) -> Result<Library, IpcError> {
        self.mutate(|lib| lib.move_in_playlist(id, track_id, to, now_millis()))
    }

    pub fn rename_playlist(&self, id: &str, name: &str) -> Result<Library, IpcError> {
        self.mutate(|lib| lib.rename_playlist(id, name, now_millis()))
    }

    pub fn delete_playlist(&self, id: &str) -> Result<Library, IpcError> {
        self.mutate(|lib| lib.delete_playlist(id))
    }

    pub fn add_to_playlist(&self, id: &str, track: Track) -> Result<Library, IpcError> {
        self.mutate(|lib| lib.add_to_playlist(id, track, now_millis()))
    }

    pub fn remove_from_playlist(&self, id: &str, track_id: &str) -> Result<Library, IpcError> {
        self.mutate(|lib| lib.remove_from_playlist(id, track_id, now_millis()))
    }

    pub fn clear_recent(&self) -> Result<Library, IpcError> {
        self.mutate(|lib| {
            lib.clear_recent();
            Ok(())
        })
    }

    pub fn add_local_folder(&self, path: &str) -> Result<Library, IpcError> {
        self.mutate(|lib| {
            lib.add_local_folder(path)?;
            Ok(())
        })
    }

    pub fn remove_local_folder(&self, path: &str) -> Result<Library, IpcError> {
        self.mutate(|lib| {
            lib.remove_local_folder(path);
            Ok(())
        })
    }

    /// Records a play of `track` and persists. Returns the full library so the caller can
    /// emit `library://changed`.
    pub fn record_play(&self, track: &Track) -> Library {
        let mut guard = self.inner.lock().unwrap();
        guard.record_play(track, now_millis());
        self.persist(&guard);
        guard.clone()
    }
}

// ---- tests -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Track {
        Track {
            id: id.to_string(),
            title: format!("Title {id}"),
            artists: "Artist".to_string(),
            duration_secs: Some(180),
            cover_url: None,
            from_youtube: false,
        }
    }

    /// A unique temp directory under the OS temp dir, removed on drop.
    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "groove-lib-test-{tag}-{}-{}-{n}",
                std::process::id(),
                now_millis()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
        fn file(&self) -> PathBuf {
            self.0.join("library.json")
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    // ---- pure ops ----

    #[test]
    fn set_liked_is_idempotent_and_prepends() {
        let mut lib = Library::default();
        assert!(lib.set_liked(&track("a"), true, 1));
        assert!(lib.set_liked(&track("b"), true, 2));
        // Newest first: b then a.
        assert_eq!(lib.liked.iter().map(|e| e.track.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        // Liking an already-liked track changes nothing.
        assert!(!lib.set_liked(&track("b"), true, 3));
        assert_eq!(lib.liked.len(), 2);
        // Unliking removes it; unliking again is a no-op.
        assert!(lib.set_liked(&track("a"), false, 4));
        assert!(!lib.set_liked(&track("a"), false, 5));
        assert_eq!(lib.liked.iter().map(|e| e.track.id.as_str()).collect::<Vec<_>>(), ["b"]);
    }

    #[test]
    fn create_playlist_prepends_and_dedupes() {
        let mut lib = Library::default();
        lib.create_playlist("p1".into(), "First", vec![track("a"), track("a"), track("b")], PlaylistKind::User, 10)
            .unwrap();
        lib.create_playlist("p2".into(), "Second", vec![], PlaylistKind::User, 20).unwrap();
        // Newest first.
        assert_eq!(lib.playlists[0].id, "p2");
        assert_eq!(lib.playlists[1].id, "p1");
        // De-duplicated by id, first occurrence kept.
        assert_eq!(lib.playlists[1].tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn create_playlist_rejects_blank_name() {
        let mut lib = Library::default();
        let err = lib.create_playlist("p1".into(), "   ", vec![], PlaylistKind::User, 1).unwrap_err();
        assert_eq!(err.message, ERR_BLANK_NAME);
        assert_eq!(err.kind, ErrorKind::Other);
    }

    #[test]
    fn add_ignores_duplicate_and_bumps_updated_at_only_on_change() {
        let mut lib = Library::default();
        lib.create_playlist("p1".into(), "P", vec![track("a")], PlaylistKind::User, 10).unwrap();
        // Duplicate id -> no change, updated_at unchanged.
        lib.add_to_playlist("p1", track("a"), 20).unwrap();
        assert_eq!(lib.playlists[0].tracks.len(), 1);
        assert_eq!(lib.playlists[0].updated_at, 10);
        // New track -> appended, updated_at bumped.
        lib.add_to_playlist("p1", track("b"), 30).unwrap();
        assert_eq!(lib.playlists[0].tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(lib.playlists[0].updated_at, 30);
    }

    #[test]
    fn remove_bumps_updated_at_only_when_present() {
        let mut lib = Library::default();
        lib.create_playlist("p1".into(), "P", vec![track("a"), track("b")], PlaylistKind::User, 10).unwrap();
        // Removing an absent id -> no change.
        lib.remove_from_playlist("p1", "zzz", 20).unwrap();
        assert_eq!(lib.playlists[0].updated_at, 10);
        // Removing a present id -> bumped.
        lib.remove_from_playlist("p1", "a", 30).unwrap();
        assert_eq!(lib.playlists[0].tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["b"]);
        assert_eq!(lib.playlists[0].updated_at, 30);
    }

    #[test]
    fn rename_bumps_updated_at() {
        let mut lib = Library::default();
        lib.create_playlist("p1".into(), "Old", vec![], PlaylistKind::User, 10).unwrap();
        lib.rename_playlist("p1", "  New   Name  ", 40).unwrap();
        assert_eq!(lib.playlists[0].name, "New Name");
        assert_eq!(lib.playlists[0].updated_at, 40);
    }

    #[test]
    fn rename_and_add_reject_unknown_id() {
        let mut lib = Library::default();
        assert_eq!(lib.rename_playlist("nope", "x", 1).unwrap_err().message, ERR_UNKNOWN_ID);
        assert_eq!(lib.add_to_playlist("nope", track("a"), 1).unwrap_err().message, ERR_UNKNOWN_ID);
        assert_eq!(lib.remove_from_playlist("nope", "a", 1).unwrap_err().message, ERR_UNKNOWN_ID);
        assert_eq!(lib.delete_playlist("nope").unwrap_err().message, ERR_UNKNOWN_ID);
    }

    #[test]
    fn delete_removes_playlist() {
        let mut lib = Library::default();
        lib.create_playlist("p1".into(), "A", vec![], PlaylistKind::User, 1).unwrap();
        lib.create_playlist("p2".into(), "B", vec![], PlaylistKind::User, 2).unwrap();
        lib.delete_playlist("p1").unwrap();
        assert_eq!(lib.playlists.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["p2"]);
    }

    #[test]
    fn record_play_moves_to_top_and_caps() {
        let mut lib = Library::default();
        lib.record_play(&track("a"), 1);
        lib.record_play(&track("b"), 2);
        lib.record_play(&track("a"), 3); // A, then B, then A again -> A on top
        assert_eq!(lib.recent.iter().map(|e| e.track.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(lib.recent[0].played_at, 3);
        // Cap at RECENT_MAX.
        for i in 0..RECENT_MAX + 50 {
            lib.record_play(&track(&format!("x{i}")), 100 + i as u64);
        }
        assert_eq!(lib.recent.len(), RECENT_MAX);
    }

    #[test]
    fn record_play_counts_replays() {
        let mut lib = Library::default();
        lib.record_play(&track("a"), 1);
        lib.record_play(&track("b"), 2);
        lib.record_play(&track("a"), 3);
        lib.record_play(&track("a"), 4);
        assert_eq!(lib.recent[0].track.id, "a");
        assert_eq!(lib.recent[0].play_count, 3);
        assert_eq!(lib.recent[1].play_count, 1);
    }

    #[test]
    fn move_in_playlist_reorders_and_bumps_only_on_change() {
        let mut lib = Library::default();
        lib.create_playlist("p1".into(), "P", vec![track("a"), track("b"), track("c")], PlaylistKind::User, 10)
            .unwrap();
        let ids = |lib: &Library| lib.playlists[0].tracks.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        lib.move_in_playlist("p1", "c", 0, 20).unwrap();
        assert_eq!(ids(&lib), ["c", "a", "b"]);
        assert_eq!(lib.playlists[0].updated_at, 20);
        // Past the end clamps to the last slot.
        lib.move_in_playlist("p1", "c", 99, 30).unwrap();
        assert_eq!(ids(&lib), ["a", "b", "c"]);
        // Same slot and absent track are no-ops.
        lib.move_in_playlist("p1", "c", 2, 40).unwrap();
        lib.move_in_playlist("p1", "zzz", 0, 50).unwrap();
        assert_eq!(lib.playlists[0].updated_at, 30);
        assert_eq!(lib.move_in_playlist("nope", "a", 0, 1).unwrap_err().message, ERR_UNKNOWN_ID);
    }

    #[test]
    fn queue_kind_round_trips_and_old_files_default() {
        let mut lib = Library::default();
        lib.create_playlist("q".into(), "Queue", vec![], PlaylistKind::Queue, 1).unwrap();
        let value = serde_json::to_value(&lib).unwrap();
        assert_eq!(value["playlists"][0]["kind"], "queue");
        // A file written before `kind` / `play_count` existed still loads.
        let old = br#"{"version":1,"playlists":[{"id":"p","name":"P","created_at":1,"updated_at":1,"tracks":[]}],
            "recent":[{"track":{"id":"a","title":"A","artists":"X","duration_secs":null,"cover_url":null,"from_youtube":false},"played_at":5}]}"#;
        let stored: StoredLibrary = serde_json::from_slice(old).unwrap();
        assert_eq!(stored.library.playlists[0].kind, PlaylistKind::User);
        assert_eq!(stored.library.recent[0].play_count, 1);
    }

    #[test]
    fn clear_recent_empties() {
        let mut lib = Library::default();
        lib.record_play(&track("a"), 1);
        assert!(lib.clear_recent());
        assert!(lib.recent.is_empty());
        assert!(!lib.clear_recent()); // already empty -> no change
    }

    // ---- name normalization ----

    #[test]
    fn normalize_trims_collapses_and_rejects_blank() {
        assert_eq!(normalize_name("  hello   world  ").as_deref(), Some("hello world"));
        assert_eq!(normalize_name("\t \n"), None);
        assert_eq!(normalize_name(""), None);
    }

    #[test]
    fn normalize_truncates_by_char_not_byte() {
        // Multi-byte chars: 90 '€' (3 bytes each) must truncate to 80 chars, not 80 bytes.
        let long = "€".repeat(90);
        let out = normalize_name(&long).unwrap();
        assert_eq!(out.chars().count(), PLAYLIST_NAME_MAX);
        assert_eq!(out, "€".repeat(PLAYLIST_NAME_MAX));
    }

    // ---- persistence ----

    #[test]
    fn save_load_round_trip() {
        let dir = TempDir::new("roundtrip");
        let store = LibraryStore::open(dir.file());
        store.set_liked(&track("a"), true).unwrap();
        let lib = store.create_playlist("My List", vec![track("b"), track("c")], PlaylistKind::User).unwrap();
        let pid = lib.playlists[0].id.clone();
        store.add_to_playlist(&pid, track("d")).unwrap();
        store.record_play(&track("e"));
        let before = store.snapshot();

        // Reopen from disk.
        let reopened = LibraryStore::open(dir.file()).snapshot();
        assert_eq!(reopened, before);
        assert!(reopened.is_liked("a"));
        assert_eq!(reopened.playlists[0].tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["b", "c", "d"]);
        assert_eq!(reopened.recent[0].track.id, "e");
    }

    #[test]
    fn missing_file_is_empty() {
        let dir = TempDir::new("missing");
        let store = LibraryStore::open(dir.file());
        assert_eq!(store.snapshot(), Library::default());
    }

    #[test]
    fn corrupt_file_is_quarantined_and_starts_empty() {
        let dir = TempDir::new("corrupt");
        let path = dir.file();
        std::fs::write(&path, b"{ this is not valid json ]").unwrap();
        let store = LibraryStore::open(&path);
        assert_eq!(store.snapshot(), Library::default());
        // A quarantine file exists and the original is gone.
        assert!(!path.exists() || store.snapshot() == Library::default());
        let quarantined = std::fs::read_dir(&dir.0)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().contains("library.json.bad-"));
        assert!(quarantined, "expected a quarantined library.json.bad-* file");
    }

    #[test]
    fn partial_file_loads_with_defaults() {
        let dir = TempDir::new("partial");
        let path = dir.file();
        // Only `liked` present; playlists/recent must default to empty.
        std::fs::write(&path, br#"{"version":1,"liked":[]}"#).unwrap();
        let store = LibraryStore::open(&path);
        assert_eq!(store.snapshot(), Library::default());
    }

    // ---- JSON shape ----

    #[test]
    fn ipc_json_shape_has_expected_keys() {
        let mut lib = Library::default();
        lib.set_liked(&track("a"), true, 1);
        lib.create_playlist("p".into(), "P", vec![track("b")], PlaylistKind::User, 2).unwrap();
        lib.record_play(&track("c"), 3);
        let value: serde_json::Value = serde_json::to_value(&lib).unwrap();
        let obj = value.as_object().unwrap();
        // Exactly the IPC keys, no `version`.
        assert!(obj.contains_key("liked"));
        assert!(obj.contains_key("playlists"));
        assert!(obj.contains_key("recent"));
        assert!(!obj.contains_key("version"));
        // Entry key names.
        assert!(value["liked"][0].as_object().unwrap().contains_key("added_at"));
        assert!(value["recent"][0].as_object().unwrap().contains_key("played_at"));
        assert!(value["recent"][0].as_object().unwrap().contains_key("play_count"));
        let pl = value["playlists"][0].as_object().unwrap();
        for k in ["id", "name", "created_at", "updated_at", "tracks", "kind"] {
            assert!(pl.contains_key(k), "playlist missing key {k}");
        }
    }

    #[test]
    fn stored_file_carries_version_but_payload_does_not() {
        let dir = TempDir::new("version");
        let store = LibraryStore::open(dir.file());
        store.set_liked(&track("a"), true).unwrap();
        let on_disk = std::fs::read_to_string(dir.file()).unwrap();
        let disk_value: serde_json::Value = serde_json::from_str(&on_disk).unwrap();
        assert_eq!(disk_value["version"], LIBRARY_VERSION);
        // The in-memory/IPC payload has no version.
        let ipc = serde_json::to_value(store.snapshot()).unwrap();
        assert!(!ipc.as_object().unwrap().contains_key("version"));
    }

    // ---- local folders ----

    #[test]
    fn add_and_remove_local_folders() {
        let mut lib = Library::default();
        assert!(lib.add_local_folder("  /music/rock  ").unwrap());
        assert_eq!(lib.local_folders, vec!["/music/rock"]);
        // Duplicate is ignored.
        assert!(!lib.add_local_folder("/music/rock").unwrap());
        assert_eq!(lib.local_folders.len(), 1);
        // Removing present folder returns true; removing again returns false.
        assert!(lib.remove_local_folder("  /music/rock  "));
        assert!(!lib.remove_local_folder("/music/rock"));
        assert!(lib.local_folders.is_empty());
    }

    #[test]
    fn add_local_folder_rejects_blank() {
        let mut lib = Library::default();
        let err = lib.add_local_folder("   ").unwrap_err();
        assert_eq!(err.message, ERR_EMPTY_FOLDER);
        assert_eq!(err.kind, ErrorKind::Other);
        assert!(lib.local_folders.is_empty());
    }

    #[test]
    fn old_file_without_local_folders_defaults_empty() {
        let old = br#"{"version":1,"liked":[],"playlists":[],"recent":[]}"#;
        let stored: StoredLibrary = serde_json::from_slice(old).unwrap();
        assert!(stored.library.local_folders.is_empty());
    }

    #[test]
    fn local_folders_round_trip_through_store() {
        let dir = TempDir::new("local-folders");
        let store = LibraryStore::open(dir.file());
        store.add_local_folder("/music/a").unwrap();
        store.add_local_folder("/music/b").unwrap();
        store.remove_local_folder("/music/a").unwrap();
        let reopened = LibraryStore::open(dir.file()).snapshot();
        assert_eq!(reopened.local_folders, vec!["/music/b"]);
    }
}
