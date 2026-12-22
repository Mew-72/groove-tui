//! Account operations run off the input and audio threads.
use super::{App, AppEvent, LibraryPane, Modal, PromptKind, Tab, TextInput};
use crossterm::event::KeyCode;
use groove_lib::google::{self, Collection, Snapshot};
use std::path::PathBuf;

pub enum Action {
    Connect(PathBuf),
    Refresh,
    Disconnect,
}

impl App {
    pub fn google_start(&self) -> usize {
        3 + self.lib.playlists.len()
    }

    pub fn google_selected(&self) -> Option<&Collection> {
        self.google
            .collections
            .get(self.lib_sidebar_selected.checked_sub(self.google_start())?)
    }

    pub fn google_action(&mut self, action: Action) {
        if self.google_busy.is_some() {
            return;
        }
        self.modal = Modal::None;
        self.google_busy = Some(match &action {
            Action::Connect(_) => {
                "Approve Google access in your browser · importing YouTube library…"
            }
            Action::Refresh => "Refreshing YouTube playlists and likes…",
            Action::Disconnect => "Disconnecting Google…",
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = match action {
                Action::Connect(path) => google::sync(Some(&path)),
                Action::Refresh => google::sync(None),
                Action::Disconnect => google::logout().map(|_| Snapshot::default()),
            };
            let (snapshot, error) = match result {
                Ok(data) => (data, None),
                Err(e) => (google::load(), Some(e.to_string())),
            };
            let _ = tx.send(AppEvent::Google(snapshot, error));
        });
    }

    pub fn google_done(&mut self, snapshot: Snapshot, error: Option<String>) {
        self.google_busy = None;
        let selected = self.google_selected().map(|c| c.id.clone());
        self.google = snapshot;
        let empty = self.google.collections.is_empty();
        if self.tab == Tab::Library && (selected.is_some() || (!empty && error.is_none())) {
            let index = self
                .google
                .collections
                .iter()
                .position(|c| Some(&c.id) == selected.as_ref())
                .unwrap_or_default();
            self.lib_sidebar_selected = if empty {
                0
            } else {
                self.google_start() + index
            };
            self.lib_pane = LibraryPane::Sidebar;
            self.lib_track_selected = 0;
        }
        self.clamp_selections();
        self.google_error = error;
        if self.google_error.is_some() {
            self.set_toast("Google import failed · Library → G for details", true);
        } else if empty {
            self.set_toast("Google disconnected", false);
        } else {
            self.set_toast(self.google.summary(), false);
        }
    }

    pub fn google_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Esc | KeyCode::Char('q') => self.modal = Modal::None,
            KeyCode::Char('c') if self.google_busy.is_none() => {
                self.modal = Modal::Prompt {
                    kind: PromptKind::GoogleClient,
                    input: TextInput::new(),
                };
            }
            KeyCode::Char('r') => self.google_action(Action::Refresh),
            KeyCode::Char('d') if self.google_busy.is_none() => {
                self.modal = Modal::ConfirmDisconnect
            }
            KeyCode::Enter if !self.google.collections.is_empty() => {
                self.lib_sidebar_selected = self.google_start();
                self.lib_track_selected = 0;
                self.lib_pane = LibraryPane::Sidebar;
                self.modal = Modal::None;
            }
            _ => {}
        }
    }
}
