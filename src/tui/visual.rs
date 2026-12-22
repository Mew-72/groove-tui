//! Now playing. The cover is generated once per track and terminal size.
mod cover;
pub(super) use cover::{Colors, Cover};

use super::{format_time, theme, App, AppEvent};
use groove_lib::types::{PlayerStatus, RepeatMode, Track};
use ratatui::{
    prelude::*,
    widgets::{Block, Paragraph, Wrap},
};

const BACKGROUND: Color = Color::from_u32(0x1b2027);
const LABEL: Color = Color::from_u32(0xffb467);
const VALUE: Color = Color::from_u32(0xabd6f8);
const DOT: Color = Color::from_u32(0x68727c);

impl App {
    pub fn load_art(&mut self) {
        self.art = Cover::Empty;
        if !self.visual {
            return;
        }
        let Some(track) = self.current_track.clone() else {
            return;
        };
        self.art = Cover::Loading;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let event = match cover::load(&track) {
                Some(image) => AppEvent::Art(track.id, image),
                None => AppEvent::ArtUnavailable(track.id),
            };
            let _ = tx.send(event);
        });
    }
}

// Terminal cells are roughly twice as tall as they are wide.
fn panels(area: Rect) -> (Rect, Rect) {
    let area = area.inner(Margin {
        horizontal: 2,
        vertical: u16::from(area.height >= 14),
    });
    let (width, height) = (area.width, area.height);
    let scale = |rows: u16| ((u32::from(rows) * 3 + 2) / 5) as u16;
    if width < 58 {
        let rows = scale((width / 2).min((u32::from(height.saturating_sub(5)) * 2 / 3) as u16));
        let split = rows + u16::from(rows > 0);
        return (
            Rect::new(area.x + (width - 2 * rows) / 2, area.y, rows * 2, rows),
            Rect::new(area.x, area.y + split, width, height.saturating_sub(split)),
        );
    }
    let rows = scale(height.min((width - 31) / 2).min(80));
    let gap = 4;
    let info = (width - rows * 2 - gap).min(65);
    let x = area.x + (width - 2 * rows - info - gap) / 2;
    (
        Rect::new(x, area.y + (height - rows) / 2, 2 * rows, rows),
        Rect::new(x + 2 * rows + gap, area.y, info, height),
    )
}

fn stat(label: &'static str, value: impl Into<String>, width: u16) -> Line<'static> {
    let value = Span::styled(value.into(), VALUE);
    let dots = (width as usize).saturating_sub(label.len() + value.width() + 3);
    Line::from(vec![
        Span::styled(format!("{label}: "), LABEL),
        Span::styled(".".repeat(dots), DOT),
        Span::raw(" "),
        value,
    ])
}

fn spectrum(bands: [f32; 12]) -> Line<'static> {
    let bars: String = bands
        .iter()
        .map(|b| {
            ['·', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][(b.clamp(0., 1.) * 8.).round() as usize]
        })
        .collect();
    Line::styled(bars, theme::accent())
}

fn details(app: &App, track: &Track, area: Rect) -> Vec<Line<'static>> {
    // Keep very long titles from displacing all the stats in compact terminals.
    let limit = if area.height < 19 {
        area.width as usize
    } else {
        2 * area.width as usize
    };
    let mut lines = vec![
        Line::styled(
            super::ui::truncate(&track.title, limit),
            Style::default().fg(Color::White).bold(),
        ),
        Line::styled(super::ui::truncate(&track.artists, limit), VALUE),
    ];
    let (w, h) = (area.width, area.height);
    let duration = if app.duration_secs > 0. {
        app.duration_secs
    } else {
        track.duration_secs.unwrap_or_default() as f64
    };
    let source = if track.is_local() {
        "Local file"
    } else if track.from_youtube {
        "YouTube"
    } else {
        "YouTube Music"
    };
    let total = if duration > 0. {
        format_time(duration)
    } else {
        "--:--".into()
    };
    let elapsed = format!("{} / {total}", format_time(app.position_secs));
    if h >= 10 {
        lines.push(Line::raw(""))
    }
    lines.push(stat("Source", source, w));
    lines.push(stat("Time", elapsed, w));
    if h >= 11 && duration > 0. {
        lines.push(stat(
            "Remaining",
            format_time(duration - app.position_secs),
            w,
        ));
    }
    if h >= 9 {
        let plays = app
            .lib
            .recent
            .iter()
            .find(|e| e.track.id == track.id)
            .map(|e| e.play_count.to_string())
            .unwrap_or_else(|| "—".into());
        lines.push(stat("Recent plays", plays, w));
        lines.push(stat(
            "Liked",
            if app.lib.is_liked(&track.id) {
                "Yes"
            } else {
                "No"
            },
            w,
        ));
    }
    if h >= 17 {
        lines.push(Line::raw(""));
        lines.push(Line::styled("- Playback", theme::accent().bold()));
        lines.push(stat("Repeat", format!("{:?}", app.repeat), w));
        lines.push(stat("Shuffle", if app.shuffle { "On" } else { "Off" }, w));
        if h >= 19 {
            lines.push(stat(
                "Transition",
                if app.fade_ms == 0 {
                    "Gapless".into()
                } else {
                    format!("{} ms fade", app.fade_ms)
                },
                w,
            ));
        }
    }
    if h >= 5 {
        let bands = if app.status == PlayerStatus::Playing {
            app.engine.spectrum()
        } else {
            [0.; 12]
        };
        lines.push(spectrum(bands));
    }
    if h >= 13 {
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            format!("- Up next · {} queued", app.upcoming.len()),
            theme::accent().bold(),
        ));
        let next = if app.repeat == RepeatMode::One {
            Some(track)
        } else {
            app.upcoming
                .first()
                .or_else(|| (app.repeat == RepeatMode::All).then_some(track))
        };
        if let Some(next) = next {
            lines.push(Line::styled(next.title.clone(), Color::White));
            if h >= 18 {
                lines.push(Line::styled(next.artists.clone(), VALUE))
            }
        }
    }
    lines
}

pub fn draw(f: &mut Frame, app: &mut App, area: Rect) {
    f.render_widget(Block::default().bg(BACKGROUND), area);
    let (art, info) = panels(area);
    app.art.draw(f, art, &app.art_colors);
    let Some(track) = app.current_track.as_ref() else {
        f.render_widget(
            Paragraph::new("Play a song to see its cover and stats.")
                .style(VALUE)
                .wrap(Wrap { trim: true }),
            info,
        );
        return;
    };
    let lines = details(app, track, info);
    let padding = info.height.saturating_sub(lines.len() as u16) / 2;
    let body = Rect::new(info.x, info.y + padding, info.width, info.height - padding);
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), body);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cover_is_three_fifths_of_available_size() {
        let art = panels(Rect::new(0, 0, 120, 32)).0;
        assert_eq!((art.width, art.height), (36, 18));
        assert_eq!(panels(Rect::new(0, 0, 44, 37)).0.height, 12);
    }
    #[test]
    fn art_and_stats_fit_across_terminal_sizes() {
        for w in [20, 38, 61, 62, 80, 121, 240] {
            for h in [1, 5, 12, 14, 20, 26, 57, 140] {
                let rect = Rect::new(0, 2, w, h);
                let (art, stats) = panels(rect);
                assert_eq!(art.width, art.height * 2);
                assert!(art.right() <= rect.right() && stats.right() <= rect.right());
                assert!(art.bottom() <= rect.bottom() && stats.bottom() <= rect.bottom());
                if w >= 62 {
                    assert!(art.right() < stats.left())
                } else {
                    assert!(art.bottom() <= stats.top())
                }
            }
        }
    }
}
