//! Ratatui rendering for Groove's header, tabs, now-playing bar, hints/toast, and modals.

use groove_lib::library::PlaylistKind;
use groove_lib::lrc;
use groove_lib::types::{PlayerStatus, RepeatMode, Track};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

use groove_lib::feed::discovery::Hit;
use super::theme;
use super::{App, HomePane, LibraryPane, LyricsState, Modal, PromptKind, QueuePane, Tab, format_time};

pub fn render(f: &mut Frame, app: &mut App) {
    let area = f.area();
    if area.width < 20 || area.height < 8 {
        let msg = Paragraph::new("Terminal too small")
            .alignment(Alignment::Center)
            .style(theme::muted());
        f.render_widget(msg, area);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // Header + divider
            Constraint::Min(3),    // Main content
            Constraint::Length(4), // Now Playing box
            Constraint::Length(1), // Toast or keybinding hints
        ])
        .split(area);

    render_header(f, app, chunks[0]);
    if app.visual { super::visual::draw(f, app, chunks[1]); } else { render_main(f, app, chunks[1]); }
    render_now_playing(f, app, chunks[2]);
    render_bottom_bar(f, app, chunks[3]);

    if !matches!(app.modal, Modal::None) {
        render_modal(f, app, area);
    }
}

fn render_header(f: &mut Frame, app: &App, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    let mut left_spans = vec![
        Span::styled(" GROOVE ", theme::brand()),
        Span::styled("│ ", theme::muted()),
    ];
    for tab in Tab::ALL {
        let is_active = tab == app.tab;
        let num = format!("{} ", tab.index() + 1);
        let label = tab.title();
        if is_active {
            left_spans.push(Span::styled(num, theme::active_tab()));
            left_spans.push(Span::styled(label, theme::active_tab()));
        } else {
            left_spans.push(Span::styled(num, theme::muted()));
            left_spans.push(Span::styled(label, theme::inactive_tab()));
        }
        left_spans.push(Span::raw("  "));
    }

    let repeat_label = match app.repeat {
        RepeatMode::Off => "Off",
        RepeatMode::All => "All",
        RepeatMode::One => "One",
    };
    let vol_pct = (app.volume * 100.0).round() as i32;
    let right_spans = vec![
        Span::styled(
            format!("● {}", theme::status_label(app.status)),
            theme::status_style(app.status),
        ),
        Span::styled("  │  ", theme::muted()),
        Span::styled(if app.shuffle { "SHF Rpt:" } else { "Rpt:" }, theme::muted()),
        Span::styled(
            repeat_label,
            if app.repeat == RepeatMode::Off {
                theme::subtle()
            } else {
                theme::accent()
            },
        ),
        Span::styled("  │  ", theme::muted()),
        Span::styled("Vol:", theme::muted()),
        Span::styled(format!("{vol_pct}% "), theme::subtle()),
    ];

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(10), Constraint::Length(36)])
        .split(rows[0]);

    f.render_widget(Paragraph::new(Line::from(left_spans)), cols[0]);
    f.render_widget(
        Paragraph::new(Line::from(right_spans)).alignment(Alignment::Right),
        cols[1],
    );

    let rule = "─".repeat(rows[1].width as usize);
    f.render_widget(Paragraph::new(rule).style(theme::muted()), rows[1]);
}

fn render_main(f: &mut Frame, app: &App, area: Rect) {
    match app.tab {
        Tab::Home => render_home(f, app, area),
        Tab::Search => render_search(f, app, area),
        Tab::Library => render_library(f, app, area),
        Tab::Queue => render_queue(f, app, area),
        Tab::Lyrics => render_lyrics(f, app, area),
    }
}

fn render_home(f: &mut Frame, app: &App, area: Rect) {
    if app.album_loading {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme::border_focused())
            .title(Line::from(vec![Span::styled(" Album ", theme::title())]));
        let p = Paragraph::new("Loading album tracks…")
            .block(block)
            .style(theme::muted())
            .alignment(Alignment::Center);
        f.render_widget(p, area);
        return;
    }

    if let Some((album, tracks)) = &app.album_view {
        let year = album
            .year
            .map(|y| format!(" ({y})"))
            .unwrap_or_default();
        let title = format!(" ← Esc Back  │  {} — {}{} ", album.title, album.artist, year);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme::border_focused())
            .title(Line::from(vec![Span::styled(title, theme::title())]));
        let inner = block.inner(area);
        f.render_widget(block, area);

        if tracks.is_empty() {
            f.render_widget(
                Paragraph::new("No tracks in this album.")
                    .style(theme::muted())
                    .alignment(Alignment::Center),
                inner,
            );
            return;
        }

        let sel = app.album_selected.min(tracks.len().saturating_sub(1));
        let items: Vec<ListItem> = tracks
            .iter()
            .enumerate()
            .map(|(idx, t)| track_list_item(t, app, inner.width, None, idx == sel))
            .collect();
        let mut state = ListState::default();
        state.select(Some(sel));
        let list = List::new(items).highlight_style(theme::selected_row());
        f.render_stateful_widget(list, inner, &mut state);
        return;
    }

    let direction = if area.width < 64 {
        Direction::Vertical
    } else {
        Direction::Horizontal
    };
    let panes = Layout::default()
        .direction(direction)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    // Charts pane
    let charts_focused = app.home_pane == HomePane::Charts;
    let charts_block = Block::default()
        .borders(Borders::ALL)
        .border_style(if charts_focused {
            theme::border_focused()
        } else {
            theme::border_unfocused()
        })
        .title(Line::from(vec![Span::styled(
            format!(" Charts ({}) ", app.charts.len()),
            if charts_focused {
                theme::accent().add_modifier(Modifier::BOLD)
            } else {
                theme::subtle()
            },
        )]));
    let charts_inner = charts_block.inner(panes[0]);
    f.render_widget(charts_block, panes[0]);

    if app.charts_loading && app.charts.is_empty() {
        f.render_widget(
            Paragraph::new("Loading charts…")
                .style(theme::muted())
                .alignment(Alignment::Center),
            charts_inner,
        );
    } else if let Some(err) = &app.charts_error {
        f.render_widget(
            Paragraph::new(err.as_str())
                .style(theme::error())
                .wrap(Wrap { trim: true }),
            charts_inner,
        );
    } else if app.charts.is_empty() {
        f.render_widget(
            Paragraph::new("No chart tracks available.")
                .style(theme::muted())
                .alignment(Alignment::Center),
            charts_inner,
        );
    } else {
        let sel = app.charts_selected.min(app.charts.len().saturating_sub(1));
        let items: Vec<ListItem> = app
            .charts
            .iter()
            .enumerate()
            .map(|(idx, t)| {
                track_list_item(t, app, charts_inner.width, None, charts_focused && idx == sel)
            })
            .collect();
        let mut state = ListState::default();
        if charts_focused {
            state.select(Some(sel));
        }
        let list = List::new(items).highlight_style(theme::selected_row());
        f.render_stateful_widget(list, charts_inner, &mut state);
    }

    // New Releases pane
    let rel_focused = app.home_pane == HomePane::NewReleases;
    let rel_block = Block::default()
        .borders(Borders::ALL)
        .border_style(if rel_focused {
            theme::border_focused()
        } else {
            theme::border_unfocused()
        })
        .title(Line::from(vec![Span::styled(
            format!(" New Releases ({}) ", app.releases.len()),
            if rel_focused {
                theme::accent().add_modifier(Modifier::BOLD)
            } else {
                theme::subtle()
            },
        )]));
    let rel_inner = rel_block.inner(panes[1]);
    f.render_widget(rel_block, panes[1]);

    if app.releases_loading && app.releases.is_empty() {
        f.render_widget(
            Paragraph::new("Loading new releases…")
                .style(theme::muted())
                .alignment(Alignment::Center),
            rel_inner,
        );
    } else if let Some(err) = &app.releases_error {
        f.render_widget(
            Paragraph::new(err.as_str())
                .style(theme::error())
                .wrap(Wrap { trim: true }),
            rel_inner,
        );
    } else if app.releases.is_empty() {
        f.render_widget(
            Paragraph::new("No new releases available.")
                .style(theme::muted())
                .alignment(Alignment::Center),
            rel_inner,
        );
    } else {
        let sel = app
            .releases_selected
            .min(app.releases.len().saturating_sub(1));
        let items: Vec<ListItem> = app
            .releases
            .iter()
            .enumerate()
            .map(|(idx, album)| {
                let year = album
                    .year
                    .map(|y| format!(" {y}"))
                    .unwrap_or_default();
                let right_len = year.chars().count();
                let avail = (rel_inner.width as usize).saturating_sub(right_len + 4);
                let title_artist = if album.artist.is_empty() {
                    album.title.clone()
                } else {
                    format!("{} · {}", album.title, album.artist)
                };
                let left = truncate(&title_artist, avail);
                let pad = avail.saturating_sub(left.chars().count());
                if rel_focused && idx == sel {
                    let text = format!("  {left}{}{year}", " ".repeat(pad));
                    ListItem::new(Line::from(Span::styled(text, theme::selected_row())))
                } else {
                    let spans = vec![
                        Span::styled("  ", theme::muted()),
                        Span::raw(left),
                        Span::raw(" ".repeat(pad)),
                        Span::styled(year, theme::muted()),
                    ];
                    ListItem::new(Line::from(spans))
                }
            })
            .collect();
        let mut state = ListState::default();
        if rel_focused {
            state.select(Some(sel));
        }
        let list = List::new(items).highlight_style(theme::selected_row());
        f.render_stateful_widget(list, rel_inner, &mut state);
    }
}

fn render_search(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1)])
        .split(area);

    let input_block = Block::default()
        .borders(Borders::ALL)
        .border_style(if app.search_focused {
            theme::border_focused()
        } else {
            theme::border_unfocused()
        })
        .title(Line::from(vec![Span::styled(
            if app.search_focused {
                " Search (Enter to run · Esc to navigate) "
            } else {
                " Search (/ to edit) "
            },
            if app.search_focused {
                theme::accent().add_modifier(Modifier::BOLD)
            } else {
                theme::subtle()
            },
        )]));

    let input_line = app
        .search_input
        .render_line("Press / to search YouTube Music & YouTube…", app.search_focused);

    f.render_widget(Paragraph::new(input_line).block(input_block), chunks[0]);

    let title = if app.search_loading {
        format!(" Searching \"{}\"… ", app.last_search_query)
    } else if !app.search_results.is_empty() {
        format!(" {} ({}) ", app.last_search_query, app.search_results.len())
    } else {
        " Results ".to_string()
    };

    let results_block = Block::default()
        .borders(Borders::ALL)
        .border_style(if !app.search_focused {
            theme::border_focused()
        } else {
            theme::border_unfocused()
        })
        .title(Line::from(vec![Span::styled(
            title,
            if !app.search_focused {
                theme::accent().add_modifier(Modifier::BOLD)
            } else {
                theme::subtle()
            },
        )]));
    let inner = results_block.inner(chunks[1]);
    f.render_widget(results_block, chunks[1]);

    if app.search_loading {
        f.render_widget(
            Paragraph::new("Searching YouTube Music & YouTube…")
                .style(theme::muted())
                .alignment(Alignment::Center),
            inner,
        );
    } else if let Some(err) = &app.search_error {
        f.render_widget(
            Paragraph::new(err.as_str())
                .style(theme::error())
                .wrap(Wrap { trim: true }),
            inner,
        );
    } else if app.search_results.is_empty() {
        let hint = if app.last_search_query.is_empty() {
            "Search songs or use album:, artist:, playlist: or community:"
        } else {
            "No results found."
        };
        f.render_widget(
            Paragraph::new(hint)
                .style(theme::muted())
                .alignment(Alignment::Center),
            inner,
        );
    } else {
        let sel = app
            .search_selected
            .min(app.search_results.len().saturating_sub(1));
        let items: Vec<ListItem> = app
            .search_results
            .iter()
            .enumerate()
            .map(|(idx, t)| {
                match t {
                    Hit::Song(song) => track_list_item(song, app, inner.width, None, !app.search_focused && idx == sel),
                    Hit::Artist(_, name) => ListItem::new(format!("  [Artist] {name}")),
                    Hit::Album(a) => ListItem::new(format!("  [Album] {} · {} {}", a.title, a.artist, a.year.map(|y| y.to_string()).unwrap_or_default())),
                    Hit::Playlist(p) => ListItem::new(format!("  [Playlist] {} · {}", p.title, p.artist)),
                }
            })
            .collect();
        let mut state = ListState::default();
        if !app.search_focused {
            state.select(Some(sel));
        }
        let list = List::new(items).highlight_style(theme::selected_row());
        f.render_stateful_widget(list, inner, &mut state);
    }
}

fn render_library(f: &mut Frame, app: &App, area: Rect) {
    let sidebar_w = (area.width * 28 / 100).clamp(20, 30);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(sidebar_w), Constraint::Min(10)])
        .split(area);

    let sidebar_focused = app.lib_pane == LibraryPane::Sidebar;
    let sidebar_block = Block::default()
        .borders(Borders::ALL)
        .border_style(if sidebar_focused {
            theme::border_focused()
        } else {
            theme::border_unfocused()
        })
        .title(Line::from(vec![Span::styled(
            " Library ",
            if sidebar_focused {
                theme::accent().add_modifier(Modifier::BOLD)
            } else {
                theme::subtle()
            },
        )]));
    let sb_inner = sidebar_block.inner(cols[0]);
    f.render_widget(sidebar_block, cols[0]);

    let mut sb_items: Vec<ListItem> = Vec::with_capacity(4 + app.lib.playlists.len());
    let liked_text = format!("♥ Liked ({})", app.lib.liked.len());
    sb_items.push(if sidebar_focused && app.lib_sidebar_selected == 0 {
        ListItem::new(Line::from(Span::styled(liked_text, theme::selected_row())))
    } else {
        ListItem::new(Line::from(vec![
            Span::styled("♥ ", theme::heart()),
            Span::raw(format!("Liked ({})", app.lib.liked.len())),
        ]))
    });
    let recent_text = format!("◷ Recent ({})", app.lib.recent.len());
    sb_items.push(if sidebar_focused && app.lib_sidebar_selected == 1 {
        ListItem::new(Line::from(Span::styled(recent_text, theme::selected_row())))
    } else {
        ListItem::new(Line::from(vec![
            Span::styled("◷ ", theme::accent()),
            Span::raw(format!("Recent ({})", app.lib.recent.len())),
        ]))
    });
    let local_count = if app.local_scanning {
        "…".to_string()
    } else {
        app.local_tracks.len().to_string()
    };
    let local_text = format!("♫ Local ({local_count})");
    sb_items.push(if sidebar_focused && app.lib_sidebar_selected == 2 {
        ListItem::new(Line::from(Span::styled(local_text, theme::selected_row())))
    } else {
        ListItem::new(Line::from(vec![
            Span::styled("♫ ", theme::badge_local()),
            Span::raw(format!("Local ({local_count})")),
        ]))
    });
    // Visual non-selectable divider at visual row 3.
    let divider_w = sb_inner.width.saturating_sub(2) as usize;
    let label = " Playlists ";
    let dashes = divider_w.saturating_sub(label.len());
    let left_d = dashes / 2;
    let right_d = dashes - left_d;
    sb_items.push(ListItem::new(Line::from(Span::styled(
        format!("{}{label}{}", "─".repeat(left_d), "─".repeat(right_d)),
        theme::muted(),
    ))));
    for (p_idx, pl) in app.lib.playlists.iter().enumerate() {
        let icon = if pl.kind == PlaylistKind::Queue {
            "≡ "
        } else {
            "♪ "
        };
        let max_name = (sb_inner.width as usize).saturating_sub(8);
        let name = truncate(&pl.name, max_name);
        if sidebar_focused && app.lib_sidebar_selected == p_idx + 3 {
            let text = format!("{icon}{name} ({})", pl.tracks.len());
            sb_items.push(ListItem::new(Line::from(Span::styled(
                text,
                theme::selected_row(),
            ))));
        } else {
            sb_items.push(ListItem::new(Line::from(vec![
                Span::styled(icon, theme::muted()),
                Span::raw(format!("{name} ({})", pl.tracks.len())),
            ])));
        }
    }

    for collection in &app.google.collections {
        let name = truncate(&collection.name, (sb_inner.width as usize).saturating_sub(10));
        sb_items.push(ListItem::new(format!("YT {name} ({})", collection.tracks.len())));
    }

    let mut sb_state = ListState::default();
    let visual_sel = if app.lib_sidebar_selected < 3 {
        app.lib_sidebar_selected
    } else {
        app.lib_sidebar_selected + 1
    };
    sb_state.select(Some(visual_sel.min(sb_items.len().saturating_sub(1))));
    let sb_list = List::new(sb_items).highlight_style(if sidebar_focused {
        theme::selected_row()
    } else {
        Style::default()
            .fg(theme::accent().fg.unwrap_or(Color::Cyan))
            .add_modifier(Modifier::BOLD)
    });
    f.render_stateful_widget(sb_list, sb_inner, &mut sb_state);

    // Tracks pane
    let tracks_focused = app.lib_pane == LibraryPane::Tracks;
    let (heading, tracks, show_play_counts) = match app.lib_sidebar_selected {
        0 => (
            format!(" Liked ({}) ", app.lib.liked.len()),
            app.lib.liked.iter().map(|e| e.track.clone()).collect::<Vec<_>>(),
            false,
        ),
        1 => (
            format!(" Recent ({}) ", app.lib.recent.len()),
            app.lib.recent.iter().map(|e| e.track.clone()).collect::<Vec<_>>(),
            true,
        ),
        2 => {
            let title = if app.local_scanning {
                " Scanning local folders... ".to_string()
            } else {
                format!(
                    " Local Music — {} folder(s), {} song(s) ",
                    app.lib.local_folders.len(),
                    app.local_tracks.len()
                )
            };
            (title, app.local_tracks.clone(), false)
        }
        i => {
            if let Some(collection) = app.google_selected() {
                (
                    format!(" YouTube · {} ({}) ", collection.name, collection.tracks.len()),
                    collection.tracks.clone(),
                    false,
                )
            } else if let Some(pl) = app.lib.playlists.get(i - 3) {
                (
                    format!(" {} ({}) ", pl.name, pl.tracks.len()),
                    pl.tracks.clone(),
                    false,
                )
            } else {
                (" Tracks ".to_string(), Vec::new(), false)
            }
        }
    };

    let tracks_block = Block::default()
        .borders(Borders::ALL)
        .border_style(if tracks_focused {
            theme::border_focused()
        } else {
            theme::border_unfocused()
        })
        .title(Line::from(vec![Span::styled(
            heading,
            if tracks_focused {
                theme::accent().add_modifier(Modifier::BOLD)
            } else {
                theme::subtle()
            },
        )]));
    let tr_inner = tracks_block.inner(cols[1]);
    f.render_widget(tracks_block, cols[1]);

    if tracks.is_empty() {
        let msg = match app.lib_sidebar_selected {
            0 => "No liked songs yet — press f on any track.",
            1 => "Nothing played recently.",
            2 if app.local_scanning => "Scanning local music folders...",
            2 => "No local songs yet. Press F to add a music folder (e.g. C:\\Users\\You\\Music), or u to refresh.",
            _ if app.google_selected().is_some() => "No available YouTube videos in this list.",
            _ => "Empty playlist — press p on any track to add it.",
        };
        f.render_widget(
            Paragraph::new(msg)
                .style(theme::muted())
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true }),
            tr_inner,
        );
        return;
    }

    let sel = app.lib_track_selected.min(tracks.len().saturating_sub(1));
    let items: Vec<ListItem> = tracks
        .iter()
        .enumerate()
        .map(|(idx, t)| {
            let extra = if show_play_counts {
                app.lib
                    .recent
                    .get(idx)
                    .map(|e| format!("×{}", e.play_count))
            } else {
                None
            };
            track_list_item(
                t,
                app,
                tr_inner.width,
                extra.as_deref(),
                tracks_focused && idx == sel,
            )
        })
        .collect();
    let mut tr_state = ListState::default();
    if tracks_focused {
        tr_state.select(Some(sel));
    }
    let tr_list = List::new(items).highlight_style(theme::selected_row());
    f.render_stateful_widget(tr_list, tr_inner, &mut tr_state);
}

fn render_queue(f: &mut Frame, app: &App, area: Rect) {
    let direction = if area.width < 64 {
        Direction::Vertical
    } else {
        Direction::Horizontal
    };
    let panes = Layout::default()
        .direction(direction)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    // Upcoming
    let up_focused = app.queue_pane == QueuePane::Upcoming;
    let up_block = Block::default()
        .borders(Borders::ALL)
        .border_style(if up_focused {
            theme::border_focused()
        } else {
            theme::border_unfocused()
        })
        .title(Line::from(vec![Span::styled(
            format!(" Upcoming ({}) ", app.upcoming.len()),
            if up_focused {
                theme::accent().add_modifier(Modifier::BOLD)
            } else {
                theme::subtle()
            },
        )]));
    let up_inner = up_block.inner(panes[0]);
    f.render_widget(up_block, panes[0]);

    if app.upcoming.is_empty() {
        f.render_widget(
            Paragraph::new("Queue is empty — press a on a track to add.")
                .style(theme::muted())
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true }),
            up_inner,
        );
    } else {
        let sel = app
            .upcoming_selected
            .min(app.upcoming.len().saturating_sub(1));
        let items: Vec<ListItem> = app
            .upcoming
            .iter()
            .enumerate()
            .map(|(idx, t)| {
                track_list_item(t, app, up_inner.width, None, up_focused && idx == sel)
            })
            .collect();
        let mut state = ListState::default();
        if up_focused {
            state.select(Some(sel));
        }
        let list = List::new(items).highlight_style(theme::selected_row());
        f.render_stateful_widget(list, up_inner, &mut state);
    }

    // History
    let hist_focused = app.queue_pane == QueuePane::History;
    let hist_block = Block::default()
        .borders(Borders::ALL)
        .border_style(if hist_focused {
            theme::border_focused()
        } else {
            theme::border_unfocused()
        })
        .title(Line::from(vec![Span::styled(
            format!(" History ({}) ", app.history.len()),
            if hist_focused {
                theme::accent().add_modifier(Modifier::BOLD)
            } else {
                theme::subtle()
            },
        )]));
    let hist_inner = hist_block.inner(panes[1]);
    f.render_widget(hist_block, panes[1]);

    if app.history.is_empty() {
        f.render_widget(
            Paragraph::new("No tracks played yet.")
                .style(theme::muted())
                .alignment(Alignment::Center),
            hist_inner,
        );
    } else {
        let sel = app
            .history_selected
            .min(app.history.len().saturating_sub(1));
        let items: Vec<ListItem> = app
            .history
            .iter()
            .enumerate()
            .map(|(idx, t)| {
                track_list_item(t, app, hist_inner.width, None, hist_focused && idx == sel)
            })
            .collect();
        let mut state = ListState::default();
        if hist_focused {
            state.select(Some(sel));
        }
        let list = List::new(items).highlight_style(theme::selected_row());
        f.render_stateful_widget(list, hist_inner, &mut state);
    }
}

fn render_lyrics(f: &mut Frame, app: &App, area: Rect) {
    let title = match &app.lyrics {
        LyricsState::Loaded {
            synced: true,
            source,
            offset_ms,
            ..
        } => {
            let src = source.as_deref().unwrap_or("Synced");
            format!(" Lyrics · {src} · offset: {offset_ms:+}ms  [ / ] ")
        }
        LyricsState::Loaded {
            synced: false,
            source,
            ..
        } => {
            let src = source.as_deref().unwrap_or("Plain");
            format!(" Lyrics · {src} (plain) ")
        }
        _ => " Lyrics ".to_string(),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_focused())
        .title(Line::from(vec![Span::styled(
            title,
            theme::accent().add_modifier(Modifier::BOLD),
        )]));
    let inner = block.inner(area);
    f.render_widget(block, area);

    match &app.lyrics {
        LyricsState::Idle => {
            f.render_widget(
                Paragraph::new("Play a track to see lyrics.")
                    .style(theme::muted())
                    .alignment(Alignment::Center),
                center_vertically(inner, 1),
            );
        }
        LyricsState::Loading => {
            f.render_widget(
                Paragraph::new("Loading lyrics…")
                    .style(theme::muted())
                    .alignment(Alignment::Center),
                center_vertically(inner, 1),
            );
        }
        LyricsState::Empty { source } => {
            let msg = match source {
                Some(s) => format!("No lyrics found ({s})."),
                None => "No lyrics found for this track.".to_string(),
            };
            f.render_widget(
                Paragraph::new(msg)
                    .style(theme::muted())
                    .alignment(Alignment::Center),
                center_vertically(inner, 1),
            );
        }
        LyricsState::Loaded {
            lines,
            plain,
            synced,
            offset_ms,
            ..
        } => {
            let height = inner.height as usize;
            if height == 0 {
                return;
            }
            if *synced && !lines.is_empty() {
                let active = lrc::active_index(lines, app.position_secs, *offset_ms);
                let focus = active.unwrap_or(0);
                let half = height / 2;
                let max_start = lines.len().saturating_sub(height);
                let start = focus.saturating_sub(half).min(max_start);
                let end = (start + height).min(lines.len());

                let mut display: Vec<Line> = Vec::with_capacity(end - start);
                for (idx, line) in lines.iter().enumerate().take(end).skip(start) {
                    let is_active = active == Some(idx);
                    let is_past = active.is_some_and(|a| idx < a);
                    if line.is_gap {
                        let style = if is_active {
                            theme::lyric_active()
                        } else {
                            theme::lyric_gap()
                        };
                        display.push(Line::from(Span::styled("· · ·", style)));
                    } else if is_active {
                        display.push(Line::from(Span::styled(&line.text, theme::lyric_active())));
                    } else if is_past {
                        display.push(Line::from(Span::styled(&line.text, theme::lyric_past())));
                    } else {
                        display.push(Line::from(Span::styled(&line.text, theme::lyric_upcoming())));
                    }
                }
                let p = Paragraph::new(display).alignment(Alignment::Center);
                f.render_widget(p, inner);
            } else {
                let max_start = plain.len().saturating_sub(height);
                let start = app.lyrics_scroll.min(max_start);
                let end = (start + height).min(plain.len());
                let display: Vec<Line> = plain[start..end]
                    .iter()
                    .map(|l| Line::from(Span::styled(l.as_str(), theme::lyric_upcoming())))
                    .collect();
                let p = Paragraph::new(display)
                    .alignment(Alignment::Center)
                    .wrap(Wrap { trim: false });
                f.render_widget(p, inner);
            }
        }
    }
}

fn render_now_playing(f: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme::border_unfocused())
        .title(Line::from(vec![Span::styled(" Now Playing ", theme::muted())]));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if inner.height == 0 {
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(inner);

    // Row 1: Track info + heart + level meter
    let meter_w = 10usize;
    let info_w = (rows[0].width as usize).saturating_sub(meter_w + 2);
    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(8), Constraint::Length(meter_w as u16)])
        .split(rows[0]);

    let info_line = match &app.current_track {
        Some(track) => {
            let liked = app.lib.is_liked(&track.id);
            let (badge_text, badge_style) = track_badge(track);
            let badge = Span::styled(badge_text, badge_style);
            let title = truncate(&track.title, info_w / 2 + 12);
            let rem = info_w.saturating_sub(title.chars().count() + 12);
            let artist = truncate(&track.artists, rem);
            let mut spans = vec![
                badge,
                Span::styled(title, theme::title()),
            ];
            if !artist.is_empty() {
                spans.push(Span::styled(" · ", theme::muted()));
                spans.push(Span::styled(artist, theme::subtle()));
            }
            if liked {
                spans.push(Span::styled("  ♥", theme::heart()));
            }
            Line::from(spans)
        }
        None => Line::from(Span::styled("Nothing playing", theme::muted())),
    };
    f.render_widget(Paragraph::new(info_line), top_cols[0]);

    // Compact audio level meter (only active when playing)
    let meter = if app.status == PlayerStatus::Playing {
        render_level_meter(app.level, 8)
    } else {
        Line::from(Span::styled("        ", theme::muted()))
    };
    f.render_widget(
        Paragraph::new(meter).alignment(Alignment::Right),
        top_cols[1],
    );

    // Row 2: Progress bar
    if rows.len() > 1 {
        let pos_str = format_time(app.position_secs);
        let dur_str = if app.duration_secs > 0.0 {
            format_time(app.duration_secs)
        } else {
            "--:--".to_string()
        };
        let ratio = if app.duration_secs > 0.0 {
            (app.position_secs / app.duration_secs).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let label_w = pos_str.len() + dur_str.len() + 2;
        let bar_w = (rows[1].width as usize).saturating_sub(label_w);
        let filled = ((bar_w as f64) * ratio).round() as usize;
        let filled = filled.min(bar_w);
        let empty = bar_w.saturating_sub(filled);

        let bar_line = Line::from(vec![
            Span::styled(format!("{pos_str} "), theme::subtle()),
            Span::styled("━".repeat(filled), theme::progress_filled()),
            Span::styled("─".repeat(empty), theme::progress_empty()),
            Span::styled(format!(" {dur_str}"), theme::muted()),
        ]);
        f.render_widget(Paragraph::new(bar_line), rows[1]);
    }
}

fn render_bottom_bar(f: &mut Frame, app: &App, area: Rect) {
    if let Some((msg, is_err, _)) = &app.toast {
        let style = if *is_err {
            theme::error()
        } else {
            theme::accent()
        };
        let prefix = if *is_err { " ! " } else { " • " };
        let p = Paragraph::new(Line::from(vec![
            Span::styled(prefix, style),
            Span::styled(msg.as_str(), style),
        ]));
        f.render_widget(p, area);
        return;
    }

    if let Some(title) = &app.radio_loading {
        f.render_widget(Paragraph::new(format!(" Loading radio for {title}…")).style(theme::accent()), area);
        return;
    }

    if let Some(message) = app.google_busy {
        f.render_widget(Paragraph::new(message).style(theme::accent()), area);
        return;
    }

    let hints: &[(&str, &str)] = match app.tab {
        _ if app.visual => &[
            ("v/Esc", "Back"), ("Space", "Play/Pause"), ("</>", "Prev/Next"),
            (",/.", "Seek"), ("f", "Like"), ("g", "Radio"), ("+/-", "Volume"),
        ],
        Tab::Home if app.album_view.is_some() => &[
            ("Enter", "Play all from here"),
            ("s", "Save all"),
            ("a", "Queue"),
            ("g", "Radio"),
            ("p", "Playlist"),
            ("f", "Like"),
            ("Esc", "Back"),
            ("?", "Help"),
            ("q", "Quit"),
        ],
        Tab::Home => &[
            ("F5", "Retry"),
            ("h/l", "Pane"),
            ("Enter", "Play/Open"),
            ("a", "Queue"),
            ("g", "Radio"),
            ("p", "Playlist"),
            ("f", "Like"),
            ("?", "Help"),
            ("q", "Quit"),
        ],
        Tab::Search if app.search_focused => &[
            ("Enter", "Search"),
            ("↓/Esc", "Results"),
            ("Ctrl+C", "Quit"),
        ],
        Tab::Search => &[
            ("/", "Edit"),
            ("Enter", "Play"),
            ("a", "Queue"),
            ("g", "Radio"),
            ("p", "Playlist"),
            ("f", "Like"),
            ("?", "Help"),
            ("q", "Quit"),
        ],
        Tab::Library if app.google_selected().is_some() => &[
            ("G", "Google"),
            ("Enter", "Play/Open"),
            ("s", "Save copy"),
            ("F5", "Sync"),
            ("p", "Playlist"),
            ("g", "Radio"),
            ("?", "Help"),
        ],
        Tab::Library if app.lib_sidebar_selected == 2 => &[
            ("G", "Google"),
            ("h/l", "Pane"),
            ("Enter", "Play"),
            ("u/F5", "Refresh"),
            ("F", "Add Folder"),
            ("M", "Folders"),
            ("a", "Queue"),
            ("p", "Playlist"),
            ("?", "Help"),
            ("q", "Quit"),
        ],
        Tab::Library => &[
            ("G", "Google"),
            ("h/l", "Pane"),
            ("Enter", "Play"),
            ("n", "New"),
            ("F", "Add Folder"),
            ("M", "Folders"),
            ("R", "Rename"),
            ("d", "Del/Rm"),
            ("c", "Clr"),
            ("?", "Help"),
            ("q", "Quit"),
        ],
        Tab::Queue => &[
            ("h/l", "Pane"),
            ("Enter", "Play"),
            ("Shift+↑/↓", "Move"),
            ("d", "Remove"),
            ("c", "Clear"),
            ("s", "Save PL"),
            ("?", "Help"),
            ("q", "Quit"),
        ],
        Tab::Lyrics => &[
            ("[ / ]", "Offset ±250ms"),
            ("j/k", "Scroll"),
            ("Space", "Play/Pause"),
            ("f", "Like"),
            ("?", "Help"),
            ("q", "Quit"),
        ],
    };

    let mut spans = vec![Span::raw(" ")];
    for (i, (k, d)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", theme::muted()));
        }
        spans.push(Span::styled(*k, theme::key_hint_key()));
        spans.push(Span::styled(format!(" {d}"), theme::key_hint_desc()));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_modal(f: &mut Frame, app: &App, area: Rect) {
    match &app.modal {
        Modal::None => {}
        Modal::Google | Modal::ConfirmDisconnect => {
            let rect = centered_rect(area, 70, 15);
            f.render_widget(Clear, rect);
            let block = Block::default().borders(Borders::ALL)
                .border_style(theme::border_focused()).title(" Google · YouTube ");
            let mut lines = if matches!(app.modal, Modal::ConfirmDisconnect) {
                vec![Line::from(" Revoke Google access and remove the imported lists?"),
                     Line::from(" Local copies, queue and history will remain."),
                     Line::from(""), Line::styled(" y Disconnect    Esc Cancel", theme::accent())]
            } else {
                vec![
                    Line::styled(if app.google.collections.is_empty() {
                        " No imported lists".into()
                    } else { format!(" {}", app.google.summary()) }, theme::title()),
                    Line::from(" Read-only access. Playlists and likes are cached locally."),
                    Line::from(""),
                    Line::styled(" c  Connect with Google", theme::accent()),
                    Line::from("    Enter a Desktop OAuth JSON file path, then use your browser."),
                    Line::from(" r  Refresh playlists and likes"),
                    Line::from(" d  Disconnect and remove cached lists"),
                    Line::from(" Enter  Browse imports      Esc  Close"),
                    Line::from(""),
                ]
            };
            if let Some(status) = app.google_busy {
                lines.push(Line::styled(status, theme::accent()));
            } else if let Some(err) = &app.google_error {
                lines.push(Line::styled(err.as_str(), theme::error()));
            }
            f.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }), rect);
        }
        Modal::Help => {
            let popup = centered_rect(area, 64.min(area.width.saturating_sub(4)), 30.min(area.height.saturating_sub(2)));
            f.render_widget(Clear, popup);
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border_focused())
                .title(Line::from(vec![Span::styled(
                    " Keybindings (Esc/?/q to close) ",
                    theme::title(),
                )]));
            let lines = vec![
                Line::from(Span::styled("Global", theme::accent().add_modifier(Modifier::BOLD))),
                help_row("1–5 / Tab", "Switch / cycle tabs"),
                help_row("Space", "Play / Pause"),
                help_row("X / L", "Crossfade duration / volume leveling"),
                help_row("T / v", "Cycle theme / artwork and spectrum"),
                help_row("< / >", "Previous / Next track"),
                help_row(", / .", "Seek -5s / +5s"),
                help_row("- / + (=)", "Volume -5% / +5%"),
                help_row("r", "Cycle repeat (Off / All / One)"),
                help_row("f", "Like / unlike selected or current track"),
                help_row("/", "Jump to Search and focus input"),
                help_row("?", "Toggle this help overlay"),
                help_row("q / Ctrl+C", "Quit"),
                Line::from(""),
                Line::from(Span::styled("Navigation & Actions", theme::accent().add_modifier(Modifier::BOLD))),
                help_row("j/k or ↑/↓", "Move selection / scroll lyrics"),
                help_row("h/l or ←/→", "Switch pane"),
                help_row("Esc", "Back / unfocus search / close modal"),
                help_row("Enter", "Play track / open album / confirm"),
                help_row("a / N / S", "Enqueue / play next / shuffle"),
                help_row("Shift+↑/↓ or K/J", "Move upcoming track up / down"),
                help_row("g", "Radio from selected or playing track"),
                help_row("G in Library", "Google account and YouTube import"),
                help_row("p", "Add selected track to playlist"),
                help_row("n / R / d", "New / rename / delete playlist or remove item"),
                help_row("F / M / u", "Add / manage / refresh local folders (or F5)"),
                help_row("c / s", "Clear recent or queue / save album or queue"),
                help_row("[ / ]", "Adjust lyric offset -250ms / +250ms"),
            ];
            f.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }), popup);
        }
        Modal::AddToPlaylist { track, selected } => {
            let h = (app.lib.playlists.len() as u16 + 5).clamp(7, 16).min(area.height.saturating_sub(2));
            let w = 52.min(area.width.saturating_sub(4));
            let popup = centered_rect(area, w, h);
            f.render_widget(Clear, popup);

            let title = format!(" Add \"{}\" to playlist ", truncate(&track.title, 26));
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border_focused())
                .title(Line::from(vec![Span::styled(title, theme::title())]));
            let inner = block.inner(popup);
            f.render_widget(block, popup);

            if app.lib.playlists.is_empty() {
                f.render_widget(
                    Paragraph::new("No playlists yet.\nPress n in Library to create one.")
                        .style(theme::muted())
                        .alignment(Alignment::Center),
                    center_vertically(inner, 2),
                );
            } else {
                let items: Vec<ListItem> = app
                    .lib
                    .playlists
                    .iter()
                    .map(|p| {
                        ListItem::new(Line::from(vec![
                            Span::styled(" ♪ ", theme::muted()),
                            Span::raw(format!("{} ({})", p.name, p.tracks.len())),
                        ]))
                    })
                    .collect();
                let mut state = ListState::default();
                state.select(Some((*selected).min(app.lib.playlists.len().saturating_sub(1))));
                let list = List::new(items).highlight_style(theme::selected_row());
                f.render_stateful_widget(list, inner, &mut state);
            }
        }
        Modal::LocalFolders { selected } => {
            let h = (app.lib.local_folders.len() as u16 + 6)
                .clamp(8, 18)
                .min(area.height.saturating_sub(2));
            let w = 68.min(area.width.saturating_sub(4));
            let popup = centered_rect(area, w, h);
            f.render_widget(Clear, popup);

            let title = format!(" Local Music Folders ({}) ", app.lib.local_folders.len());
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border_focused())
                .title(Line::from(vec![Span::styled(title, theme::title())]));
            let inner = block.inner(popup);
            f.render_widget(block, popup);

            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(1), Constraint::Length(1)])
                .split(inner);

            if app.lib.local_folders.is_empty() {
                f.render_widget(
                    Paragraph::new("No music folders added yet.\nPress a to add a folder.")
                        .style(theme::muted())
                        .alignment(Alignment::Center),
                    center_vertically(rows[0], 2),
                );
            } else {
                let max_path = (rows[0].width as usize).saturating_sub(4);
                let items: Vec<ListItem> = app
                    .lib
                    .local_folders
                    .iter()
                    .map(|dir| {
                        let shown = truncate(dir, max_path);
                        ListItem::new(Line::from(vec![
                            Span::styled("  ", theme::muted()),
                            Span::raw(shown),
                        ]))
                    })
                    .collect();
                let mut state = ListState::default();
                state.select(Some((*selected).min(app.lib.local_folders.len().saturating_sub(1))));
                let list = List::new(items).highlight_style(theme::selected_row());
                f.render_stateful_widget(list, rows[0], &mut state);
            }

            if rows.len() > 1 {
                f.render_widget(
                    Paragraph::new("a Add folder  d Remove  r Rescan  Esc Close")
                        .style(theme::muted())
                        .alignment(Alignment::Center),
                    rows[1],
                );
            }
        }
        Modal::Prompt { kind, input } => {
            let (heading, w, hint) = match kind {
                PromptKind::GoogleClient => (
                    " Connect Google · Desktop client JSON path ",
                    72.min(area.width.saturating_sub(4)),
                    "Enter opens your browser · Esc cancel",
                ),
                PromptKind::SaveGoogle => (
                    " Save a local playlist copy ",
                    50.min(area.width.saturating_sub(4)),
                    "Enter confirm · Esc cancel",
                ),
                PromptKind::NewPlaylist => (
                    " New Playlist ",
                    50.min(area.width.saturating_sub(4)),
                    "Enter confirm · Esc cancel",
                ),
                PromptKind::RenamePlaylist { .. } => (
                    " Rename Playlist ",
                    50.min(area.width.saturating_sub(4)),
                    "Enter confirm · Esc cancel",
                ),
                PromptKind::SaveAlbum => (
                    " Save All as Playlist ",
                    50.min(area.width.saturating_sub(4)),
                    "Enter confirm · Esc cancel",
                ),
                PromptKind::SaveQueueAsPlaylist => (
                    " Save Queue as Playlist ",
                    50.min(area.width.saturating_sub(4)),
                    "Enter confirm · Esc cancel",
                ),
                PromptKind::AddLocalFolder => (
                    " Add Music Folder ",
                    68.min(area.width.saturating_sub(4)),
                    "Paste or type a folder path (quotes OK) · Enter confirm · Esc cancel",
                ),
            };
            let h = 5.min(area.height.saturating_sub(2));
            let popup = centered_rect(area, w, h);
            f.render_widget(Clear, popup);

            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(theme::border_focused())
                .title(Line::from(vec![Span::styled(heading, theme::title())]));
            let inner = block.inner(popup);
            f.render_widget(block, popup);

            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(1), Constraint::Length(1), Constraint::Min(0)])
                .split(inner);
            f.render_widget(Paragraph::new(input.render_line("", true)), rows[0]);
            if rows.len() > 2 {
                f.render_widget(
                    Paragraph::new(hint)
                        .style(theme::muted())
                        .alignment(Alignment::Right),
                    rows[2],
                );
            }
        }
    }
}

fn help_row<'a>(key: &'static str, desc: &'static str) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("  {key:<16}"), theme::key_hint_key()),
        Span::styled(desc, Style::default().fg(Color::Reset)),
    ])
}

fn track_badge(track: &Track) -> (&'static str, Style) {
    if track.is_local() {
        ("[LOC] ", theme::badge_local())
    } else if track.from_youtube {
        ("[YT] ", theme::badge_yt())
    } else {
        ("[YTM] ", theme::badge_ytm())
    }
}

fn track_list_item<'a>(
    track: &Track,
    app: &App,
    width: u16,
    extra_right: Option<&str>,
    is_selected: bool,
) -> ListItem<'a> {
    let is_current = app
        .current_track
        .as_ref()
        .is_some_and(|c| c.id == track.id);
    let is_liked = app.lib.is_liked(&track.id);

    let play_prefix = if is_current { "▶ " } else { "  " };
    let (badge_text, badge_style) = track_badge(track);

    let dur_str = track
        .duration_secs
        .map(|s| format_time(s as f64))
        .unwrap_or_else(|| "--:--".to_string());
    let heart_str = if is_liked { "♥ " } else { "" };
    let extra_str = extra_right.map(|e| format!("{e} ")).unwrap_or_default();

    let fixed_left = play_prefix.chars().count() + badge_text.chars().count();
    let fixed_right = extra_str.chars().count() + heart_str.chars().count() + dur_str.chars().count() + 1;
    let avail = (width as usize).saturating_sub(fixed_left + fixed_right);

    let title_part = truncate(&track.title, avail);
    let title_len = title_part.chars().count();
    let artist_part = if !track.artists.is_empty() && title_len + 3 < avail {
        let rem = avail - title_len - 3;
        format!(" · {}", truncate(&track.artists, rem))
    } else {
        String::new()
    };
    let used = title_len + artist_part.chars().count();
    let pad = avail.saturating_sub(used);

    if is_selected {
        let mut line = String::new();
        line.push_str(play_prefix);
        line.push_str(badge_text);
        line.push_str(&title_part);
        line.push_str(&artist_part);
        line.push_str(&" ".repeat(pad));
        line.push_str(&extra_str);
        if is_liked {
            line.push_str(heart_str);
        }
        line.push_str(&dur_str);
        line.push(' ');
        return ListItem::new(Line::from(Span::styled(line, theme::selected_row())));
    }

    let mut spans = vec![
        Span::styled(
            play_prefix,
            if is_current {
                theme::accent()
            } else {
                theme::muted()
            },
        ),
        Span::styled(badge_text, badge_style),
        Span::styled(
            title_part,
            if is_current {
                theme::accent().add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            },
        ),
    ];
    if !artist_part.is_empty() {
        spans.push(Span::styled(artist_part, theme::muted()));
    }
    spans.push(Span::raw(" ".repeat(pad)));
    if !extra_str.is_empty() {
        spans.push(Span::styled(extra_str, theme::accent()));
    }
    if is_liked {
        spans.push(Span::styled(heart_str, theme::heart()));
    }
    spans.push(Span::styled(format!("{dur_str} "), theme::muted()));

    ListItem::new(Line::from(spans))
}

fn render_level_meter<'a>(level: f32, bars: usize) -> Line<'a> {
    const GLYPHS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let clamped = level.clamp(0.0, 1.0);
    let mut out = String::with_capacity(bars * 3);
    for i in 0..bars {
        // Taper shape slightly across bars so it reads as a lively compact meter.
        let threshold = (i as f32 + 0.5) / bars as f32;
        let scaled = ((clamped * 1.35) - threshold * 0.45).clamp(0.0, 1.0);
        let idx = ((scaled * (GLYPHS.len() - 1) as f32).round() as usize).min(GLYPHS.len() - 1);
        out.push(GLYPHS[idx]);
    }
    Line::from(Span::styled(out, theme::level_meter(clamped)))
}

pub(super) fn truncate(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    if max_chars == 1 {
        return "…".to_string();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

fn centered_rect(area: Rect, width: u16, height: u16) -> Rect {
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width.min(area.width), height.min(area.height))
}

fn center_vertically(area: Rect, height: u16) -> Rect {
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(area.x, y, area.width, height.min(area.height))
}
