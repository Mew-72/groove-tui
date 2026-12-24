//! Keyboard event handling for normal mode, search input, and modal dialogs.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MediaKeyCode};

use groove_lib::feed::discovery::Hit;
use super::{App, HomePane, LibraryPane, LyricsState, Modal, PromptKind, QueuePane, Tab, TextInput};

pub fn handle_key(app: &mut App, key: KeyEvent) {
    // Ctrl+C copies when a text box has select-all active; otherwise it always quits cleanly.
    if key.modifiers.contains(KeyModifiers::CONTROL)
        && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C'))
    {
        if let Modal::Prompt { input, .. } = &app.modal {
            if input.select_all && !input.is_empty() {
                if input.copy_to_clipboard() {
                    app.set_toast("Copied to clipboard", false);
                } else {
                    app.set_toast("Clipboard copy unavailable", true);
                }
                app.dirty = true;
                return;
            }
        } else if app.tab == Tab::Search && app.search_focused && app.search_input.select_all && !app.search_input.is_empty() {
            if app.search_input.copy_to_clipboard() {
                app.set_toast("Copied to clipboard", false);
            } else {
                app.set_toast("Clipboard copy unavailable", true);
            }
            app.dirty = true;
            return;
        }
        app.should_quit = true;
        return;
    }

    // Hardware / touchpad media keys always control playback, even while searching or in a modal.
    if let KeyCode::Media(media) = key.code {
        match media {
            MediaKeyCode::PlayPause => app.toggle_play_pause(),
            MediaKeyCode::Play => {
                app.engine.resume();
                app.dirty = true;
            }
            MediaKeyCode::Pause | MediaKeyCode::Stop => {
                app.engine.pause();
                app.dirty = true;
            }
            MediaKeyCode::TrackNext => {
                app.engine.next();
                app.dirty = true;
            }
            MediaKeyCode::TrackPrevious => {
                app.engine.previous();
                app.dirty = true;
            }
            MediaKeyCode::FastForward => app.seek_by(5.0),
            MediaKeyCode::Rewind => app.seek_by(-5.0),
            MediaKeyCode::LowerVolume => app.adjust_volume(-0.05),
            MediaKeyCode::RaiseVolume => app.adjust_volume(0.05),
            _ => {}
        }
        return;
    }

    // Modal dialogs capture all input.
    if !matches!(app.modal, Modal::None) {
        handle_modal_key(app, key);
        app.dirty = true;
        return;
    }

    if app.visual && matches!(key.code, KeyCode::Esc | KeyCode::Char('v')) {
        app.visual = false;
        app.dirty = true;
        return;
    }

    // Search text input captures typing until blurred.
    if app.tab == Tab::Search && app.search_focused {
        handle_search_input_key(app, key);
        app.dirty = true;
        return;
    }

    if key.code == KeyCode::Char('g') {
        let selected = if app.visual { None } else { app.selected_track() };
        if let Some(seed) = selected.or_else(|| app.current_track.clone()) {
            app.spawn_radio(seed);
        } else {
            app.set_toast("Select or play a YouTube track to start radio", false);
        }
        return;
    }

    if app.visual && key.code == KeyCode::Char('f') {
        if let Some(track) = app.current_track.clone() {
            app.toggle_like(track);
        }
        return;
    }
    if app.visual && !matches!(key.code, KeyCode::Char('X' | 'L' | 'r' | 'S' | 'T' | ' ' | '>' | '<' | '-' | '+' | '=' | ',' | '.' | 'q' | '?')) {
        app.visual = false;
        app.dirty = true;
    }
    // Normal mode global bindings.
    match key.code {
        KeyCode::Char('X' | 'L') => {
            if key.code == KeyCode::Char('X') {
                app.fade_ms = (app.fade_ms + 500) % 2000;
            } else {
                app.normalize = !app.normalize;
            }
            app.engine.audio_options(app.fade_ms, app.normalize);
            let mode = if app.fade_ms == 0 { "Gapless".to_owned() }
                else { format!("Crossfade {} ms", app.fade_ms) };
            let level = if app.normalize { "on" } else { "off" };
            app.set_toast(format!("{mode} · Leveling {level}"), false);
            return;
        }
        KeyCode::Char('T') => {
            let name = super::theme::cycle();
            app.set_toast(format!("Theme · {name}"), false);
            return;
        }
        KeyCode::Char('v') => {
            app.visual = true;
            if matches!(app.art, super::visual::Cover::Empty | super::visual::Cover::Missing) {
                app.load_art();
            }
            app.dirty = true;
            return;
        }
        KeyCode::Char('q') => {
            app.should_quit = true;
            return;
        }
        KeyCode::Char('?') => {
            app.modal = Modal::Help;
            app.dirty = true;
            return;
        }
        KeyCode::Char('1') => {
            app.switch_tab(Tab::Home);
            return;
        }
        KeyCode::Char('2') => {
            app.switch_tab(Tab::Search);
            return;
        }
        KeyCode::Char('3') => {
            app.switch_tab(Tab::Library);
            return;
        }
        KeyCode::Char('4') => {
            app.switch_tab(Tab::Queue);
            return;
        }
        KeyCode::Char('5') => {
            app.switch_tab(Tab::Lyrics);
            return;
        }
        KeyCode::Tab => {
            app.switch_tab(app.tab.next());
            return;
        }
        KeyCode::BackTab => {
            app.switch_tab(app.tab.prev());
            return;
        }
        KeyCode::Char('/') => {
            app.tab = Tab::Search;
            app.search_focused = true;
            app.search_input.select_all();
            app.dirty = true;
            return;
        }
        KeyCode::Char(' ') => {
            app.toggle_play_pause();
            return;
        }
        KeyCode::Char('<') => {
            app.engine.previous();
            app.dirty = true;
            return;
        }
        KeyCode::Char('>') => {
            app.engine.next();
            app.dirty = true;
            return;
        }
        KeyCode::Char(',') => {
            app.seek_by(-5.0);
            return;
        }
        KeyCode::Char('.') => {
            app.seek_by(5.0);
            return;
        }
        KeyCode::Char('-') => {
            app.adjust_volume(-0.05);
            return;
        }
        KeyCode::Char('+') | KeyCode::Char('=') => {
            app.adjust_volume(0.05);
            return;
        }
        KeyCode::Char('S') => {
            app.shuffle = !app.shuffle;
            if app.shuffle { app.shuffle_queue(); }
            app.set_toast(if app.shuffle { "Shuffle on" } else { "Shuffle off" }, false);
            return;
        }
        KeyCode::Char('N') => {
            if let Some(track) = app.selected_track() {
                let selected = (app.tab == Tab::Queue && app.queue_pane == QueuePane::Upcoming)
                    .then_some(app.upcoming_selected);
                app.engine.edit_upcoming(|tracks| {
                    if let Some(index) = selected.filter(|&n| tracks.get(n) == Some(&track)) {
                        tracks.remove(index);
                    }
                    tracks.insert(0, track);
                });
                app.set_toast("Playing next", false);
            }
            return;
        }
        KeyCode::Char('r') => {
            app.cycle_repeat();
            return;
        }
        KeyCode::Char('f') => {
            if let Some(track) = app.selected_track().or_else(|| app.current_track.clone()) {
                app.toggle_like(track);
            }
            return;
        }
        _ => {}
    }

    // Tab-specific navigation and actions.
    match app.tab {
        Tab::Home => handle_home_key(app, key),
        Tab::Search => handle_search_nav_key(app, key),
        Tab::Library => handle_library_key(app, key),
        Tab::Queue => handle_queue_key(app, key),
        Tab::Lyrics => handle_lyrics_key(app, key),
    }

    app.dirty = true;
}

fn handle_modal_key(app: &mut App, key: KeyEvent) {
    match &mut app.modal {
        Modal::Google => app.google_key(key.code),
        Modal::ConfirmDisconnect => match key.code {
            KeyCode::Char('y') => app.google_action(super::google::Action::Disconnect),
            KeyCode::Esc | KeyCode::Char('n') => app.modal = Modal::Google,
            _ => {}
        },
        Modal::None => {}
        Modal::Help => match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('?') => {
                app.modal = Modal::None;
            }
            _ => {}
        },
        Modal::AddToPlaylist { selected, .. } => match key.code {
            KeyCode::Esc => app.modal = Modal::None,
            KeyCode::Char('j') | KeyCode::Down => {
                if !app.lib.playlists.is_empty() {
                    *selected = (*selected + 1).min(app.lib.playlists.len() - 1);
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                *selected = selected.saturating_sub(1);
            }
            KeyCode::Enter => {
                app.add_track_to_selected_playlist();
            }
            _ => {}
        },
        Modal::LocalFolders { selected } => match key.code {
            KeyCode::Esc | KeyCode::Char('q') => app.modal = Modal::None,
            KeyCode::Char('j') | KeyCode::Down => {
                if !app.lib.local_folders.is_empty() {
                    *selected = (*selected + 1).min(app.lib.local_folders.len() - 1);
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                *selected = selected.saturating_sub(1);
            }
            KeyCode::Char('a') | KeyCode::Char('n') => {
                app.open_add_local_folder();
            }
            KeyCode::Char('d') | KeyCode::Delete => {
                app.remove_selected_local_folder();
            }
            KeyCode::Char('r') => {
                app.spawn_local_scan();
                app.set_toast("Rescanning local folders...", false);
            }
            _ => {}
        },
        Modal::Prompt { input, .. } => match key.code {
            KeyCode::Esc => app.modal = Modal::None,
            KeyCode::Enter => app.confirm_prompt(),
            KeyCode::Char('a') | KeyCode::Char('A')
                if key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                input.select_all();
            }
            KeyCode::Left => input.move_left(),
            KeyCode::Right => input.move_right(),
            KeyCode::Home => input.move_home(),
            KeyCode::End => input.move_end(),
            KeyCode::Backspace => input.backspace(),
            KeyCode::Delete => input.delete(),
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                input.insert_char(c);
            }
            _ => {}
        },
    }
}

fn handle_search_input_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => {
            app.search_input.select_all = false;
            app.search_focused = false;
        }
        KeyCode::Down => {
            if !app.search_results.is_empty() {
                app.search_input.select_all = false;
                app.search_focused = false;
            }
        }
        KeyCode::Enter => {
            let query = app.search_input.text.clone();
            app.search_input.select_all = false;
            if !query.trim().is_empty() {
                app.spawn_search(query);
            } else {
                app.search_focused = false;
            }
        }
        KeyCode::Char('a') | KeyCode::Char('A')
            if key.modifiers.contains(KeyModifiers::CONTROL) =>
        {
            app.search_input.select_all();
        }
        KeyCode::Left => app.search_input.move_left(),
        KeyCode::Right => app.search_input.move_right(),
        KeyCode::Home => app.search_input.move_home(),
        KeyCode::End => app.search_input.move_end(),
        KeyCode::Backspace => app.search_input.backspace(),
        KeyCode::Delete => app.search_input.delete(),
        KeyCode::Char(c)
            if !key.modifiers.contains(KeyModifiers::CONTROL)
                && !key.modifiers.contains(KeyModifiers::ALT) =>
        {
            app.search_input.insert_char(c);
        }
        _ => {}
    }
}

fn handle_home_key(app: &mut App, key: KeyEvent) {
    if key.code == KeyCode::F(5) && app.album_view.is_none() && !app.album_loading {
        app.fetch_home();
        return;
    }
    if app.album_view.is_some() || app.album_loading {
        match key.code {
            KeyCode::Esc => {
                if app.from_search { app.tab = Tab::Search; app.from_search = false; }
                app.album_view = None;
                app.album_loading = false;
                app.album_selected = 0;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                if let Some((_, tracks)) = &app.album_view {
                    if !tracks.is_empty() {
                        app.album_selected = (app.album_selected + 1).min(tracks.len() - 1);
                    }
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                app.album_selected = app.album_selected.saturating_sub(1);
            }
            KeyCode::Enter if !app.album_loading => app.play_selection(),
            KeyCode::Char('s') => {
                if let Some((album, tracks)) = &app.album_view {
                    if tracks.is_empty() {
                        app.set_toast("No tracks to save", false);
                    } else {
                        app.modal = Modal::Prompt {
                            kind: PromptKind::SaveAlbum,
                            input: TextInput::from_text(album.title.clone()),
                        };
                    }
                }
            }
            KeyCode::Char('a') => {
                if let Some(track) = app.selected_track() {
                    app.enqueue_track(track);
                }
            }
            KeyCode::Char('p') => {
                if let Some(track) = app.selected_track() {
                    app.open_add_to_playlist(track);
                }
            }
            _ => {}
        }
        return;
    }

    match key.code {
        KeyCode::Char('h') | KeyCode::Left => {
            app.home_pane = HomePane::Charts;
        }
        KeyCode::Char('l') | KeyCode::Right => {
            app.home_pane = HomePane::NewReleases;
        }
        KeyCode::Char('j') | KeyCode::Down => match app.home_pane {
            HomePane::Charts => {
                if !app.charts.is_empty() {
                    app.charts_selected = (app.charts_selected + 1).min(app.charts.len() - 1);
                }
            }
            HomePane::NewReleases => {
                if !app.releases.is_empty() {
                    app.releases_selected = (app.releases_selected + 1).min(app.releases.len() - 1);
                }
            }
        },
        KeyCode::Char('k') | KeyCode::Up => match app.home_pane {
            HomePane::Charts => {
                app.charts_selected = app.charts_selected.saturating_sub(1);
            }
            HomePane::NewReleases => {
                app.releases_selected = app.releases_selected.saturating_sub(1);
            }
        },
        KeyCode::Enter => match app.home_pane {
            HomePane::Charts => {
                if let Some(track) = app.charts.get(app.charts_selected).cloned() {
                    app.play_track(track);
                }
            }
            HomePane::NewReleases => {
                if let Some(album) = app.releases.get(app.releases_selected).cloned() {
                    app.spawn_album(album);
                }
            }
        },
        KeyCode::Char('a') => {
            if let Some(track) = app.selected_track() {
                app.enqueue_track(track);
            }
        }
        KeyCode::Char('p') => {
            if let Some(track) = app.selected_track() {
                app.open_add_to_playlist(track);
            }
        }
        _ => {}
    }
}

fn handle_search_nav_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => {
            if !app.search_results.is_empty() {
                app.search_selected = (app.search_selected + 1).min(app.search_results.len() - 1);
            }
        }
        KeyCode::Char('k') | KeyCode::Up => {
            if app.search_selected == 0 {
                app.search_focused = true;
            } else {
                app.search_selected = app.search_selected.saturating_sub(1);
            }
        }
        KeyCode::Enter => {
            match app.search_results.get(app.search_selected).cloned() {
                Some(Hit::Song(track)) => app.play_track(track),
                Some(Hit::Album(album)) => app.spawn_album(album),
                Some(Hit::Playlist(list)) => app.open_collection(list, true),
                Some(Hit::Artist(id, name)) => {
                    app.artist_parent = Some((app.last_search_query.clone(),
                        std::mem::take(&mut app.search_results), app.search_selected));
                    app.run_search(format!("Artist · {name}"), Some(id));
                }
                None => {}
            }
        }
        KeyCode::Esc => {
            if let Some((query, hits, selected)) = app.artist_parent.take() {
                app.last_search_query = query;
                app.search_results = hits;
                app.search_selected = selected;
                app.search_loading = false;
                app.search_error = None;
            }
        }
        KeyCode::Char('a') => {
            if let Some(track) = app.selected_track() {
                app.enqueue_track(track);
            }
        }
        KeyCode::Char('p') => {
            if let Some(track) = app.selected_track() {
                app.open_add_to_playlist(track);
            }
        }
        _ => {}
    }
}

fn handle_library_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('G') => app.modal = Modal::Google,
        KeyCode::Char('s') => {
            if let Some(list) = app.google_selected() {
                app.modal = Modal::Prompt {
                    kind: PromptKind::SaveGoogle,
                    input: TextInput::from_text(list.name.clone()),
                };
            }
        }
        KeyCode::Char('R' | 'd') | KeyCode::Delete if app.google_selected().is_some() => {
            app.set_toast("Read-only YouTube list · press s to save a local copy", false);
        }
        KeyCode::F(5) if app.google_selected().is_some() => {
            app.google_action(super::google::Action::Refresh);
        }
        KeyCode::Char('h') | KeyCode::Left => {
            app.lib_pane = LibraryPane::Sidebar;
        }
        KeyCode::Char('l') | KeyCode::Right => {
            app.lib_pane = LibraryPane::Tracks;
        }
        KeyCode::Char('j') | KeyCode::Down => match app.lib_pane {
            LibraryPane::Sidebar => {
                let count = app.sidebar_count();
                if count > 0 {
                    let next = (app.lib_sidebar_selected + 1).min(count - 1);
                    if next != app.lib_sidebar_selected {
                        app.lib_sidebar_selected = next;
                        app.lib_track_selected = 0;
                    }
                }
            }
            LibraryPane::Tracks => {
                let len = app.sidebar_tracks().len();
                if len > 0 {
                    app.lib_track_selected = (app.lib_track_selected + 1).min(len - 1);
                }
            }
        },
        KeyCode::Char('k') | KeyCode::Up => match app.lib_pane {
            LibraryPane::Sidebar => {
                let next = app.lib_sidebar_selected.saturating_sub(1);
                if next != app.lib_sidebar_selected {
                    app.lib_sidebar_selected = next;
                    app.lib_track_selected = 0;
                }
            }
            LibraryPane::Tracks => {
                app.lib_track_selected = app.lib_track_selected.saturating_sub(1);
            }
        },
        KeyCode::Enter => match app.lib_pane {
            LibraryPane::Sidebar => {
                app.lib_pane = LibraryPane::Tracks;
                app.lib_track_selected = 0;
            }
            LibraryPane::Tracks => app.play_selection(),
        },
        KeyCode::Char('n') => {
            app.modal = Modal::Prompt {
                kind: PromptKind::NewPlaylist,
                input: TextInput::new(),
            };
        }
        KeyCode::Char('F') => {
            app.open_add_local_folder();
        }
        KeyCode::Char('M') => {
            app.open_local_folders();
        }
        KeyCode::Char('u') | KeyCode::F(5) => {
            app.refresh_local_files();
        }
        KeyCode::Char('R') => {
            if let Some(pl) = app.selected_playlist().cloned() {
                app.modal = Modal::Prompt {
                    kind: PromptKind::RenamePlaylist { id: pl.id },
                    input: TextInput::from_text(pl.name),
                };
            }
        }
        KeyCode::Char('d') => match app.lib_pane {
            LibraryPane::Sidebar => {
                if app.lib_sidebar_selected == 2 {
                    app.open_local_folders();
                } else if let Some(pl) = app.selected_playlist().cloned() {
                    match app.library.delete_playlist(&pl.id) {
                        Ok(updated) => {
                            app.lib = updated;
                            app.clamp_selections();
                            app.set_toast(format!("Deleted {}", pl.name), false);
                        }
                        Err(e) => app.set_toast(e.message, true),
                    }
                }
            }
            LibraryPane::Tracks => {
                if let (Some(pl), Some(track)) = (
                    app.selected_playlist().cloned(),
                    app.sidebar_tracks().get(app.lib_track_selected).cloned(),
                ) {
                    match app.library.remove_from_playlist(&pl.id, &track.id) {
                        Ok(updated) => {
                            app.lib = updated;
                            app.clamp_selections();
                            app.set_toast(format!("Removed {} from {}", track.title, pl.name), false);
                        }
                        Err(e) => app.set_toast(e.message, true),
                    }
                }
            }
        },
        KeyCode::Char('c') => {
            if app.lib_sidebar_selected == 1 {
                match app.library.clear_recent() {
                    Ok(updated) => {
                        app.lib = updated;
                        app.clamp_selections();
                        app.set_toast("Cleared Recent history", false);
                    }
                    Err(e) => app.set_toast(e.message, true),
                }
            }
        }
        KeyCode::Char('a') => {
            if let Some(track) = app.selected_track() {
                app.enqueue_track(track);
            }
        }
        KeyCode::Char('p') => {
            if let Some(track) = app.selected_track() {
                app.open_add_to_playlist(track);
            }
        }
        _ => {}
    }
}

fn queue_step(key: KeyEvent) -> Option<isize> {
    match (key.code, key.modifiers) {
        (KeyCode::Char('J'), _) | (KeyCode::Down, KeyModifiers::SHIFT) => Some(1),
        (KeyCode::Char('K'), _) | (KeyCode::Up, KeyModifiers::SHIFT) => Some(-1),
        _ => None,
    }
}

fn move_entry<T>(tracks: &mut [T], from: usize, step: isize) -> usize {
    let to = from.saturating_add_signed(step);
    if from >= tracks.len() || to >= tracks.len() {
        return from;
    }
    tracks.swap(from, to);
    to
}

fn handle_queue_key(app: &mut App, key: KeyEvent) {
    if app.queue_pane == QueuePane::Upcoming {
        if let Some(step) = queue_step(key) {
            let from = app.upcoming_selected;
            app.engine.edit_upcoming(|tracks| {
                app.upcoming_selected = move_entry(tracks, from, step);
            });
            return;
        }
    }
    match key.code {
        KeyCode::Char('h') | KeyCode::Left => {
            app.queue_pane = QueuePane::Upcoming;
        }
        KeyCode::Char('l') | KeyCode::Right => {
            app.queue_pane = QueuePane::History;
        }
        KeyCode::Char('j') | KeyCode::Down => match app.queue_pane {
            QueuePane::Upcoming => {
                if !app.upcoming.is_empty() {
                    app.upcoming_selected = (app.upcoming_selected + 1).min(app.upcoming.len() - 1);
                }
            }
            QueuePane::History => {
                if !app.history.is_empty() {
                    app.history_selected = (app.history_selected + 1).min(app.history.len() - 1);
                }
            }
        },
        KeyCode::Char('k') | KeyCode::Up => match app.queue_pane {
            QueuePane::Upcoming => {
                app.upcoming_selected = app.upcoming_selected.saturating_sub(1);
            }
            QueuePane::History => {
                app.history_selected = app.history_selected.saturating_sub(1);
            }
        },
        KeyCode::Enter => {
            if let Some(track) = app.selected_track() {
                app.play_track(track);
            }
        }
        KeyCode::Char('d') => {
            if app.queue_pane == QueuePane::Upcoming && !app.upcoming.is_empty() {
                if let Some(removed) = app.engine.remove_upcoming(app.upcoming_selected) {
                    app.set_toast(format!("Removed {} from queue", removed.title), false);
                }
            }
        }
        KeyCode::Char('c') => {
            if app.engine.clear_upcoming() {
                app.set_toast("Cleared upcoming queue", false);
            }
        }
        KeyCode::Char('s') => {
            if app.upcoming.is_empty() {
                app.set_toast("Upcoming queue is empty", false);
            } else {
                app.modal = Modal::Prompt {
                    kind: PromptKind::SaveQueueAsPlaylist,
                    input: TextInput::new(),
                };
            }
        }
        KeyCode::Char('a') => {
            if let Some(track) = app.selected_track() {
                app.enqueue_track(track);
            }
        }
        KeyCode::Char('p') => {
            if let Some(track) = app.selected_track() {
                app.open_add_to_playlist(track);
            }
        }
        _ => {}
    }
}

fn handle_lyrics_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('[') => app.adjust_lyric_offset(-250),
        KeyCode::Char(']') => app.adjust_lyric_offset(250),
        KeyCode::Char('j') | KeyCode::Down => {
            if let LyricsState::Loaded {
                synced: false,
                plain,
                ..
            } = &app.lyrics
            {
                if !plain.is_empty() {
                    app.lyrics_scroll = (app.lyrics_scroll + 1).min(plain.len() - 1);
                }
            }
        }
        KeyCode::Char('k') | KeyCode::Up => {
            app.lyrics_scroll = app.lyrics_scroll.saturating_sub(1);
        }
        KeyCode::Char('p') => {
            if let Some(track) = app.current_track.clone() {
                app.open_add_to_playlist(track);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifted_arrows_move_the_selected_entry_without_wrapping() {
        let up = KeyEvent::new(KeyCode::Up, KeyModifiers::SHIFT);
        let down = KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT);
        assert_eq!(queue_step(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)), None);
        assert_eq!(queue_step(up), queue_step(KeyEvent::from(KeyCode::Char('K'))));
        assert_eq!(queue_step(down), queue_step(KeyEvent::from(KeyCode::Char('J'))));
        let mut tracks = ['a', 'b', 'c'];
        let mut selected = 1;
        for (key, expected) in [(up, 0), (up, 0), (down, 1), (down, 2), (down, 2)] {
            selected = move_entry(&mut tracks, selected, queue_step(key).unwrap());
            assert_eq!(selected, expected);
            assert_eq!(tracks[selected], 'b');
        }
        assert_eq!(tracks, ['a', 'c', 'b']);
        assert_eq!(move_entry::<char>(&mut [], 0, 1), 0);
    }
}
