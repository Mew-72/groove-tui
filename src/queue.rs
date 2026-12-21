//! Pure queue / history / repeat state machine.
//!
//! This holds NO audio or I/O. It decides, for each command, which track should become
//! current and how the upcoming queue and history change. The engine (player.rs) applies
//! the returned [`Transition`] by actually loading/stopping audio.

use crate::types::{RepeatMode, Track};

/// Oldest-first, capped.
pub const MAX_HISTORY: usize = 50;

/// What the engine should do after a queue operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Transition {
    /// Load and play this track.
    Play(Track),
    /// Restart the current track at position 0 (no reload).
    RestartCurrent,
    /// Nothing to do (e.g. next() with an empty queue).
    None,
    /// Queue is exhausted: go idle with position pinned at the track duration.
    Idle,
}

#[derive(Clone, Debug, Default)]
pub struct QueueState {
    pub current: Option<Track>,
    pub upcoming: Vec<Track>,
    pub history: Vec<Track>,
    pub repeat: RepeatMode,
}

impl QueueState {
    pub fn new() -> Self {
        Self::default()
    }

    fn push_history(&mut self, track: Track) {
        self.history.push(track);
        if self.history.len() > MAX_HISTORY {
            let overflow = self.history.len() - MAX_HISTORY;
            self.history.drain(0..overflow);
        }
    }

    /// `play(track)`: current -> history, load immediately, queue unchanged.
    pub fn play(&mut self, track: Track) -> Transition {
        if let Some(cur) = self.current.take() {
            if cur.id != track.id {
                self.push_history(cur);
            }
        }
        self.current = Some(track.clone());
        Transition::Play(track)
    }

    /// Start at the selection and wrap once so every other entry is upcoming.
    pub fn play_collection(&mut self, tracks: &[Track], index: usize) -> Transition {
        let Some(track) = tracks.get(index) else {
            return Transition::None;
        };
        self.upcoming = tracks[index + 1..].iter().chain(&tracks[..index]).cloned().collect();
        self.play(track.clone())
    }

    /// `enqueue(track)`: append; if idle with no current track, start it.
    pub fn enqueue(&mut self, track: Track, is_idle: bool) -> Transition {
        if self.current.is_none() && is_idle {
            self.current = Some(track.clone());
            return Transition::Play(track);
        }
        self.upcoming.push(track);
        Transition::None
    }

    /// `next()`: take queue front; empty queue = no-op.
    pub fn next(&mut self) -> Transition {
        if self.upcoming.is_empty() {
            return Transition::None;
        }
        let next = self.upcoming.remove(0);
        if let Some(cur) = self.current.take() {
            self.push_history(cur);
        }
        self.current = Some(next.clone());
        Transition::Play(next)
    }

    /// `previous()`: position > 3 s or no history -> restart current at 0;
    /// else pop history, push current to queue FRONT, play popped.
    pub fn previous(&mut self, position_secs: f64) -> Transition {
        if position_secs > 3.0 || self.history.is_empty() {
            if self.current.is_some() {
                return Transition::RestartCurrent;
            }
            return Transition::None;
        }
        let prev = self.history.pop().expect("history non-empty checked above");
        if let Some(cur) = self.current.take() {
            self.upcoming.insert(0, cur);
        }
        self.current = Some(prev.clone());
        Transition::Play(prev)
    }

    pub fn successor(&self) -> Option<&Track> {
        match self.repeat {
            RepeatMode::One => self.current.as_ref(),
            RepeatMode::All => self.upcoming.first().or(self.current.as_ref()),
            RepeatMode::Off => self.upcoming.first(),
        }
    }

    /// End of the current track with the active repeat mode.
    ///
    /// - `one`  -> replay current.
    /// - `all`  -> append finished track to END of queue, then advance
    ///             (empty queue + all -> replay current).
    /// - `off`  -> advance, or if queue empty go idle.
    pub fn end_of_track(&mut self) -> Transition {
        match self.repeat {
            RepeatMode::One => {
                if self.current.is_some() {
                    Transition::RestartCurrent
                } else {
                    Transition::Idle
                }
            }
            RepeatMode::All => {
                let Some(finished) = self.current.clone() else {
                    return Transition::Idle;
                };
                if self.upcoming.is_empty() {
                    // Only track in rotation: just replay it.
                    return Transition::RestartCurrent;
                }
                // Append finished to the end, then advance to the queue front.
                self.upcoming.push(finished);
                let next = self.upcoming.remove(0);
                if let Some(cur) = self.current.take() {
                    self.push_history(cur);
                }
                self.current = Some(next.clone());
                Transition::Play(next)
            }
            RepeatMode::Off => {
                if self.upcoming.is_empty() {
                    Transition::Idle
                } else {
                    let next = self.upcoming.remove(0);
                    if let Some(cur) = self.current.take() {
                        self.push_history(cur);
                    }
                    self.current = Some(next.clone());
                    Transition::Play(next)
                }
            }
        }
    }

    /// `set_queue(tracks)`: replaces the UPCOMING queue only.
    pub fn set_queue(&mut self, tracks: Vec<Track>) {
        self.upcoming = tracks;
    }

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.repeat = mode;
    }

    /// Removes the upcoming track at `index`, returning `None` if out of bounds.
    pub fn remove_upcoming(&mut self, index: usize) -> Option<Track> {
        if index < self.upcoming.len() {
            Some(self.upcoming.remove(index))
        } else {
            None
        }
    }

    /// Clears all upcoming tracks, returning `true` if any were removed.
    pub fn clear_upcoming(&mut self) -> bool {
        if self.upcoming.is_empty() {
            false
        } else {
            self.upcoming.clear();
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Track {
        Track {
            id: id.to_string(),
            title: id.to_string(),
            artists: "A".into(),
            duration_secs: Some(100),
            cover_url: None,
            from_youtube: false,
        }
    }

    #[test]
    fn play_moves_current_to_history() {
        let mut s = QueueState::new();
        assert_eq!(s.play(track("a")), Transition::Play(track("a")));
        assert_eq!(s.play(track("b")), Transition::Play(track("b")));
        assert_eq!(s.history, vec![track("a")]);
        assert_eq!(s.current, Some(track("b")));
        assert!(s.upcoming.is_empty());
    }

    #[test]
    fn replaying_same_track_does_not_duplicate_history() {
        let mut s = QueueState::new();
        s.play(track("a"));
        s.play(track("a"));
        assert!(s.history.is_empty());
    }

    #[test]
    fn collection_wraps_once_and_replaces_upcoming() {
        let mut s = QueueState::new();
        s.play(track("old"));
        s.set_queue(vec![track("other")]);
        let tracks = [track("a"), track("b"), track("c")];
        assert_eq!(s.play_collection(&tracks, 1), Transition::Play(track("b")));
        assert_eq!(s.history, vec![track("old")]);
        assert_eq!(s.upcoming, vec![track("c"), track("a")]);
        assert_eq!(s.play_collection(&[], 0), Transition::None);
        assert_eq!(s.upcoming, vec![track("c"), track("a")]);
        assert_eq!(s.play_collection(&tracks[..1], 0), Transition::Play(track("a")));
        assert!(s.upcoming.is_empty());
    }

    #[test]
    fn enqueue_starts_when_idle_else_appends() {
        let mut s = QueueState::new();
        assert_eq!(s.enqueue(track("a"), true), Transition::Play(track("a")));
        assert_eq!(s.enqueue(track("b"), false), Transition::None);
        assert_eq!(s.upcoming, vec![track("b")]);
    }

    #[test]
    fn next_on_empty_queue_is_noop() {
        let mut s = QueueState::new();
        s.play(track("a"));
        assert_eq!(s.next(), Transition::None);
        assert_eq!(s.current, Some(track("a")));
    }

    #[test]
    fn next_advances_and_records_history() {
        let mut s = QueueState::new();
        s.play(track("a"));
        s.set_queue(vec![track("b"), track("c")]);
        assert_eq!(s.next(), Transition::Play(track("b")));
        assert_eq!(s.history, vec![track("a")]);
        assert_eq!(s.upcoming, vec![track("c")]);
    }

    #[test]
    fn previous_restarts_when_position_past_3s() {
        let mut s = QueueState::new();
        s.play(track("a"));
        assert_eq!(s.previous(5.0), Transition::RestartCurrent);
    }

    #[test]
    fn previous_restarts_when_no_history() {
        let mut s = QueueState::new();
        s.play(track("a"));
        assert_eq!(s.previous(0.0), Transition::RestartCurrent);
    }

    #[test]
    fn previous_pops_history_and_requeues_current_to_front() {
        let mut s = QueueState::new();
        s.play(track("a"));
        s.play(track("b")); // a -> history, b current
        assert_eq!(s.previous(1.0), Transition::Play(track("a")));
        assert_eq!(s.current, Some(track("a")));
        assert_eq!(s.upcoming, vec![track("b")]); // b pushed to FRONT
        assert!(s.history.is_empty());
    }

    #[test]
    fn repeat_one_replays() {
        let mut s = QueueState::new();
        s.play(track("a"));
        s.set_repeat(RepeatMode::One);
        assert_eq!(s.end_of_track(), Transition::RestartCurrent);
        assert_eq!(s.current, Some(track("a")));
    }

    #[test]
    fn repeat_all_appends_then_advances() {
        let mut s = QueueState::new();
        s.play(track("a"));
        s.set_queue(vec![track("b")]);
        s.set_repeat(RepeatMode::All);
        assert_eq!(s.end_of_track(), Transition::Play(track("b")));
        // a appended to end of queue.
        assert_eq!(s.upcoming, vec![track("a")]);
        assert_eq!(s.history, vec![track("a")]);
    }

    #[test]
    fn repeat_all_empty_queue_replays() {
        let mut s = QueueState::new();
        s.play(track("a"));
        s.set_repeat(RepeatMode::All);
        assert_eq!(s.end_of_track(), Transition::RestartCurrent);
    }

    #[test]
    fn repeat_off_advances_or_idles() {
        let mut s = QueueState::new();
        s.play(track("a"));
        s.set_queue(vec![track("b")]);
        assert_eq!(s.end_of_track(), Transition::Play(track("b")));
        assert_eq!(s.end_of_track(), Transition::Idle);
    }

    #[test]
    fn history_is_capped_at_max() {
        let mut s = QueueState::new();
        s.play(track("first"));
        for n in 0..(MAX_HISTORY + 10) {
            s.play(track(&format!("t{n}")));
        }
        assert_eq!(s.history.len(), MAX_HISTORY);
        // Oldest ("first") has been dropped.
        assert!(!s.history.iter().any(|t| t.id == "first"));
    }

    #[test]
    fn remove_upcoming_valid_and_out_of_bounds() {
        let mut s = QueueState::new();
        s.set_queue(vec![track("a"), track("b"), track("c")]);
        assert_eq!(s.remove_upcoming(1), Some(track("b")));
        assert_eq!(s.upcoming, vec![track("a"), track("c")]);
        assert_eq!(s.remove_upcoming(2), None);
        assert_eq!(s.remove_upcoming(99), None);
        assert_eq!(s.upcoming, vec![track("a"), track("c")]);
    }

    #[test]
    fn clear_upcoming_reports_whether_anything_was_removed() {
        let mut s = QueueState::new();
        assert!(!s.clear_upcoming());
        s.set_queue(vec![track("a"), track("b")]);
        assert!(s.clear_upcoming());
        assert!(s.upcoming.is_empty());
        assert!(!s.clear_upcoming());
    }
}
