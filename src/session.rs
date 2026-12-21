use crate::types::{RepeatMode, Track};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize)]
pub struct Session {
    pub current: Option<Track>,
    pub upcoming: Vec<Track>,
    pub history: Vec<Track>,
    pub position: f64,
    pub volume: f32,
    pub repeat: RepeatMode,
    pub shuffle: bool,
    #[serde(default)]
    pub fade_ms: u64,
    #[serde(default)]
    pub normalize: bool,
}
impl Session {
    pub fn read() -> Option<Self> {
        let data = std::fs::read(crate::paths::data_dir().join("session.json")).ok()?;
        serde_json::from_slice(&data).ok()
    }
    pub fn save(&self) -> std::io::Result<()> {
        let path = crate::paths::data_dir().join("session.json");
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec(self)?)?;
        std::fs::rename(tmp, path)
    }
}

#[test]
fn round_trip_session() {
    let session = Session {
        current: None,
        upcoming: vec![],
        history: vec![],
        position: 42.5,
        volume: 0.35,
        repeat: RepeatMode::All,
        shuffle: true,
        fade_ms: 500,
        normalize: true,
    };
    let copy: Session = serde_json::from_slice(&serde_json::to_vec(&session).unwrap()).unwrap();
    assert_eq!(
        (copy.position, copy.volume, copy.repeat, copy.shuffle),
        (42.5, 0.35, RepeatMode::All, true)
    );
}
