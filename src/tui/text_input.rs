//! Single-line editable text input with cursor movement, select-all (`Ctrl+A`), and copy (`Ctrl+C`).

use std::io::Write;
use std::process::{Command, Stdio};

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use super::theme;

#[derive(Clone, Debug, Default)]
pub struct TextInput {
    pub text: String,
    /// Cursor position counted in Unicode scalar values (`char`s).
    pub cursor: usize,
    pub select_all: bool,
}

impl TextInput {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_text(text: String) -> Self {
        let cursor = text.chars().count();
        Self {
            text,
            cursor,
            select_all: false,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    #[cfg(test)]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn char_len(&self) -> usize {
        self.text.chars().count()
    }

    fn byte_index(&self, char_idx: usize) -> usize {
        self.text
            .char_indices()
            .nth(char_idx)
            .map(|(b, _)| b)
            .unwrap_or(self.text.len())
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
        self.select_all = false;
    }

    pub fn select_all(&mut self) {
        if !self.text.is_empty() {
            self.select_all = true;
            self.cursor = self.char_len();
        }
    }

    pub fn insert_char(&mut self, c: char) {
        if self.select_all {
            self.clear();
        }
        let idx = self.byte_index(self.cursor);
        self.text.insert(idx, c);
        self.cursor += 1;
    }

    pub fn backspace(&mut self) {
        if self.select_all {
            self.clear();
            return;
        }
        if self.cursor > 0 {
            self.cursor -= 1;
            let idx = self.byte_index(self.cursor);
            self.text.remove(idx);
        }
    }

    pub fn delete(&mut self) {
        if self.select_all {
            self.clear();
            return;
        }
        if self.cursor < self.char_len() {
            let idx = self.byte_index(self.cursor);
            self.text.remove(idx);
        }
    }

    pub fn move_left(&mut self) {
        if self.select_all {
            self.select_all = false;
            self.cursor = 0;
            return;
        }
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn move_right(&mut self) {
        if self.select_all {
            self.select_all = false;
            self.cursor = self.char_len();
            return;
        }
        let len = self.char_len();
        if self.cursor < len {
            self.cursor += 1;
        }
    }

    pub fn move_home(&mut self) {
        self.select_all = false;
        self.cursor = 0;
    }

    pub fn move_end(&mut self) {
        self.select_all = false;
        self.cursor = self.char_len();
    }

    /// Copies the current text to the OS clipboard using platform clipboard utilities.
    pub fn copy_to_clipboard(&self) -> bool {
        copy_text_to_clipboard(&self.text)
    }

    /// Renders the input as a ratatui `Line` with cursor indicator or select-all highlight.
    pub fn render_line(&self, placeholder: &str, focused: bool) -> Line<'static> {
        if self.text.is_empty() && !focused {
            return Line::from(Span::styled(placeholder.to_string(), theme::muted()));
        }
        if !focused {
            return Line::from(Span::raw(self.text.clone()));
        }
        if self.select_all && !self.text.is_empty() {
            return Line::from(Span::styled(
                self.text.clone(),
                Style::default()
                    .bg(Color::Cyan)
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD),
            ));
        }

        let byte = self.byte_index(self.cursor.min(self.char_len()));
        let (before, after) = self.text.split_at(byte);
        Line::from(vec![
            Span::raw(before.to_string()),
            Span::styled("▏", theme::accent()),
            Span::raw(after.to_string()),
        ])
    }
}

fn copy_text_to_clipboard(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    #[cfg(windows)]
    let candidates: &[(&str, &[&str])] = &[("clip.exe", &[])];
    #[cfg(target_os = "macos")]
    let candidates: &[(&str, &[&str])] = &[("pbcopy", &[])];
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let candidates: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];

    for (cmd, args) in candidates {
        let Ok(mut child) = Command::new(cmd)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        if let Ok(status) = child.wait() {
            if status.success() {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_insert_move_and_delete() {
        let mut ti = TextInput::from_text("helo".into());
        ti.move_left();
        ti.insert_char('l');
        assert_eq!(ti.as_str(), "hello");
        ti.move_home();
        ti.delete();
        assert_eq!(ti.as_str(), "ello");
        ti.move_end();
        ti.backspace();
        assert_eq!(ti.as_str(), "ell");
    }

    #[test]
    fn select_all_replaces_or_clears() {
        let mut ti = TextInput::from_text("old query".into());
        ti.select_all();
        assert!(ti.select_all);
        ti.insert_char('a');
        assert_eq!(ti.as_str(), "a");
        assert!(!ti.select_all);

        ti.select_all();
        ti.backspace();
        assert!(ti.is_empty());
    }

    #[test]
    fn handles_unicode_cursor_positions() {
        let mut ti = TextInput::from_text("café".into());
        assert_eq!(ti.char_len(), 4);
        ti.move_left();
        ti.insert_char('!');
        assert_eq!(ti.as_str(), "caf!é");
    }
}
