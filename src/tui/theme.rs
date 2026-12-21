//! Restrained, high-contrast terminal palette that reads cleanly on both dark and light themes.

use groove_lib::types::PlayerStatus;
use ratatui::style::{Color, Modifier, Style};

use std::sync::atomic::{AtomicUsize, Ordering};
static INDEX: AtomicUsize = AtomicUsize::new(0);
const PALETTES: [(&str, Color, Color, Color); 5] = [
    ("Groove", Color::Cyan, Color::Gray, Color::DarkGray),
    (
        "Catppuccin",
        Color::Rgb(203, 166, 247),
        Color::Rgb(205, 214, 244),
        Color::Rgb(147, 153, 178),
    ),
    (
        "Dracula",
        Color::Rgb(255, 121, 198),
        Color::Rgb(248, 248, 242),
        Color::Rgb(128, 141, 188),
    ),
    (
        "Nord",
        Color::Rgb(136, 192, 208),
        Color::Rgb(229, 233, 240),
        Color::Rgb(129, 161, 193),
    ),
    (
        "Gruvbox",
        Color::Rgb(250, 189, 47),
        Color::Rgb(235, 219, 178),
        Color::Rgb(168, 153, 132),
    ),
];
fn palette() -> (&'static str, Color, Color, Color) {
    PALETTES[INDEX.load(Ordering::Relaxed) % PALETTES.len()]
}
pub fn cycle() -> &'static str {
    INDEX.fetch_add(1, Ordering::Relaxed);
    palette().0
}
pub const HEART: Color = Color::LightRed;
pub const YT_COLOR: Color = Color::Yellow;
pub const YTM_COLOR: Color = Color::Cyan;
pub const LOCAL_COLOR: Color = Color::LightMagenta;
pub const PLAYING_COLOR: Color = Color::Green;
pub const PAUSED_COLOR: Color = Color::Yellow;
pub const LOADING_COLOR: Color = Color::Cyan;
pub const ERROR_COLOR: Color = Color::Red;
pub const IDLE_COLOR: Color = Color::DarkGray;

pub fn brand() -> Style {
    Style::default()
        .fg(palette().1)
        .add_modifier(Modifier::BOLD)
}

pub fn active_tab() -> Style {
    Style::default()
        .fg(palette().1)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
}

pub fn inactive_tab() -> Style {
    Style::default().fg(palette().2)
}

pub fn selected_row() -> Style {
    Style::default()
        .fg(Color::Black)
        .bg(palette().1)
        .add_modifier(Modifier::BOLD)
}

pub fn border_focused() -> Style {
    Style::default().fg(palette().1)
}

pub fn border_unfocused() -> Style {
    Style::default().fg(palette().3)
}

pub fn muted() -> Style {
    Style::default().fg(palette().3)
}

pub fn subtle() -> Style {
    Style::default().fg(palette().2)
}

pub fn accent() -> Style {
    Style::default().fg(palette().1)
}

pub fn title() -> Style {
    Style::default().add_modifier(Modifier::BOLD)
}

pub fn heart() -> Style {
    Style::default().fg(HEART)
}

pub fn error() -> Style {
    Style::default()
        .fg(ERROR_COLOR)
        .add_modifier(Modifier::BOLD)
}

pub fn badge_yt() -> Style {
    Style::default().fg(YT_COLOR).add_modifier(Modifier::BOLD)
}

pub fn badge_ytm() -> Style {
    Style::default().fg(YTM_COLOR).add_modifier(Modifier::BOLD)
}

pub fn badge_local() -> Style {
    Style::default()
        .fg(LOCAL_COLOR)
        .add_modifier(Modifier::BOLD)
}

pub fn status_style(status: PlayerStatus) -> Style {
    match status {
        PlayerStatus::Playing => Style::default()
            .fg(PLAYING_COLOR)
            .add_modifier(Modifier::BOLD),
        PlayerStatus::Paused => Style::default()
            .fg(PAUSED_COLOR)
            .add_modifier(Modifier::BOLD),
        PlayerStatus::Loading => Style::default()
            .fg(LOADING_COLOR)
            .add_modifier(Modifier::BOLD),
        PlayerStatus::Error => Style::default()
            .fg(ERROR_COLOR)
            .add_modifier(Modifier::BOLD),
        PlayerStatus::Idle => Style::default().fg(IDLE_COLOR),
    }
}

pub fn status_label(status: PlayerStatus) -> &'static str {
    match status {
        PlayerStatus::Playing => "PLAYING",
        PlayerStatus::Paused => "PAUSED",
        PlayerStatus::Loading => "LOADING",
        PlayerStatus::Error => "ERROR",
        PlayerStatus::Idle => "IDLE",
    }
}

pub fn lyric_active() -> Style {
    Style::default()
        .fg(palette().1)
        .add_modifier(Modifier::BOLD)
}

pub fn lyric_past() -> Style {
    Style::default().fg(palette().3)
}

pub fn lyric_upcoming() -> Style {
    Style::default().fg(Color::Reset)
}

pub fn lyric_gap() -> Style {
    Style::default()
        .fg(palette().3)
        .add_modifier(Modifier::ITALIC)
}

pub fn key_hint_key() -> Style {
    Style::default()
        .fg(palette().1)
        .add_modifier(Modifier::BOLD)
}

pub fn key_hint_desc() -> Style {
    Style::default().fg(palette().3)
}

pub fn progress_filled() -> Style {
    Style::default().fg(palette().1)
}

pub fn progress_empty() -> Style {
    Style::default().fg(palette().3)
}

pub fn level_meter(level: f32) -> Style {
    if level > 0.85 {
        Style::default().fg(ERROR_COLOR)
    } else if level > 0.55 {
        Style::default().fg(PAUSED_COLOR)
    } else {
        Style::default().fg(PLAYING_COLOR)
    }
}
