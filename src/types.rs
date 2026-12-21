//! Shared backend data and event types. Field names are snake_case.

use serde::{Deserialize, Serialize};

use crate::errors::ErrorKind;

pub const LOCAL_ID_PREFIX: &str = "local:";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Track {
    /// YouTube video id, or `local:<path>` for local audio files.
    pub id: String,
    pub title: String,
    /// Artists (YouTube Music) or channel name (YouTube), joined with ", ".
    pub artists: String,
    #[serde(default)]
    pub duration_secs: Option<u32>,
    #[serde(default)]
    pub cover_url: Option<String>,
    /// true for regular YouTube results, false for YouTube Music songs.
    pub from_youtube: bool,
}

impl Track {
    pub fn is_local(&self) -> bool {
        self.id.starts_with(LOCAL_ID_PREFIX)
    }

    pub fn local_path(&self) -> Option<&str> {
        self.id.strip_prefix(LOCAL_ID_PREFIX)
    }

    pub fn local(path: &str, title: String, artists: String, duration_secs: Option<u32>) -> Self {
        Self {
            id: format!("{LOCAL_ID_PREFIX}{path}"),
            title,
            artists,
            duration_secs,
            cover_url: None,
            from_youtube: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerStatus {
    Idle,
    Loading,
    Playing,
    Paused,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl Default for RepeatMode {
    fn default() -> Self {
        RepeatMode::Off
    }
}

/// `player://state`
#[derive(Clone, Debug, Serialize)]
pub struct PlayerStateEvent {
    pub status: PlayerStatus,
    pub track: Option<Track>,
    pub message: Option<String>,
}

/// `player://position`
#[derive(Clone, Copy, Debug, Serialize)]
pub struct PositionEvent {
    pub position_secs: f64,
    pub duration_secs: f64,
}

/// `player://level`
#[derive(Clone, Copy, Debug, Serialize)]
pub struct LevelEvent {
    pub level: f32,
}

/// `player://error`
#[derive(Clone, Debug, Serialize)]
pub struct PlayerErrorEvent {
    pub kind: ErrorKind,
    pub message: String,
}

/// `player://queue`
#[derive(Clone, Debug, Serialize)]
pub struct QueueEvent {
    pub upcoming: Vec<Track>,
    pub history: Vec<Track>,
}

/// Returned by `get_state`.
#[derive(Clone, Debug, Serialize)]
pub struct PlayerSnapshot {
    pub status: PlayerStatus,
    pub track: Option<Track>,
    pub message: Option<String>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub upcoming: Vec<Track>,
    pub history: Vec<Track>,
    pub repeat: RepeatMode,
}

/// An album card on the Home feed (`feed_new_releases`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FeedAlbum {
    /// YouTube Music album (browse) id, e.g. `MPREb_...`.
    pub id: String,
    pub title: String,
    /// Artists joined with ", ".
    pub artist: String,
    pub cover_url: Option<String>,
    pub year: Option<u16>,
}

/// Returned by `get_lyrics`.
#[derive(Clone, Debug, Serialize)]
pub struct LyricsPayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub synced_lrc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}
