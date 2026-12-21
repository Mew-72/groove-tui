//! Restrained, high-contrast terminal palette that reads cleanly on both dark and light themes.

use groove_lib::types::PlayerStatus;
use ratatui::style::{Color, Modifier, Style};

pub const ACCENT: Color = Color::Cyan;
pub const MUTED: Color = Color::DarkGray;
pub const SUBTLE: Color = Color::Gray;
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
    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
}

pub fn active_tab() -> Style {
    Style::default()
        .fg(ACCENT)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
}

pub fn inactive_tab() -> Style {
    Style::default().fg(SUBTLE)
}

pub fn selected_row() -> Style {
    Style::default()
        .fg(Color::Black)
        .bg(ACCENT)
        .add_modifier(Modifier::BOLD)
}

pub fn border_focused() -> Style {
    Style::default().fg(ACCENT)
}

pub fn border_unfocused() -> Style {
    Style::default().fg(MUTED)
}

pub fn muted() -> Style {
    Style::default().fg(MUTED)
}

pub fn subtle() -> Style {
    Style::default().fg(SUBTLE)
}

pub fn accent() -> Style {
    Style::default().fg(ACCENT)
}

pub fn title() -> Style {
    Style::default().add_modifier(Modifier::BOLD)
}

pub fn heart() -> Style {
    Style::default().fg(HEART)
}

pub fn error() -> Style {
    Style::default().fg(ERROR_COLOR).add_modifier(Modifier::BOLD)
}

pub fn badge_yt() -> Style {
    Style::default().fg(YT_COLOR).add_modifier(Modifier::BOLD)
}

pub fn badge_ytm() -> Style {
    Style::default().fg(YTM_COLOR).add_modifier(Modifier::BOLD)
}

pub fn badge_local() -> Style {
    Style::default().fg(LOCAL_COLOR).add_modifier(Modifier::BOLD)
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
    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
}

pub fn lyric_past() -> Style {
    Style::default().fg(MUTED)
}

pub fn lyric_upcoming() -> Style {
    Style::default().fg(Color::Reset)
}

pub fn lyric_gap() -> Style {
    Style::default().fg(MUTED).add_modifier(Modifier::ITALIC)
}

pub fn key_hint_key() -> Style {
    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
}

pub fn key_hint_desc() -> Style {
    Style::default().fg(MUTED)
}

pub fn progress_filled() -> Style {
    Style::default().fg(ACCENT)
}

pub fn progress_empty() -> Style {
    Style::default().fg(MUTED)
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
