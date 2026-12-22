//! Groove backend library. Pure-logic modules are unit tested here; the binary (main.rs)
//! wires them to the TUI.

pub mod audio;
pub mod errors;
pub mod feed;
pub mod library;
pub mod local;
pub mod lrc;
pub mod lyrics;
pub mod paths;
pub mod player;
pub mod queue;
pub mod resample;
pub mod source;
pub mod types;
pub mod updater;
pub mod ytdlp;
pub mod session;
mod spectrum;
mod transition;
pub mod google;
