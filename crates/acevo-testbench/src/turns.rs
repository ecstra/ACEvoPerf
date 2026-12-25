//! Turns the check of single triangles off and on again every few seconds
//! (BUILD-043). Two drives never go through the same, and within one drive
//! the seconds next to each other do. So the frames of each turn, held
//! against those of the turns beside it, say what the check wins, and the
//! driver sees at once whether anything in the picture changes with it.

use std::time::{Duration, Instant};

/// How long each turn lasts.
const TURN: Duration = Duration::from_secs(4);

/// What a frame has to say about the turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// The turns start, with the check off.
    Started,
    /// The next turn, with the check on or off.
    Turn { on: bool },
    /// The key was pressed again, and the check is on for good.
    Stopped,
}

/// The key and the turn under way.
#[derive(Debug, Default)]
pub struct Turns {
    held: bool,
    turn: Option<Turn>,
}

#[derive(Clone, Copy, Debug)]
struct Turn {
    since: Instant,
    on: bool,
}

impl Turns {
    #[must_use]
    pub const fn new() -> Turns {
        Turns {
            held: false,
            turn: None,
        }
    }

    /// Looks at the key and the clock once a frame.
    pub fn step(&mut self, now: Instant, held: bool) -> Option<News> {
        let pressed = held && !self.held;
        self.held = held;
        let Some(turn) = &mut self.turn else {
            if !pressed {
                return None;
            }
            self.turn = Some(Turn {
                since: now,
                on: false,
            });
            return Some(News::Started);
        };
        if pressed {
            self.turn = None;
            return Some(News::Stopped);
        }
        if now.saturating_duration_since(turn.since) < TURN {
            return None;
        }
        *turn = Turn {
            since: now,
            on: !turn.on,
        };
        Some(News::Turn { on: turn.on })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_takes_turns_from_one_press_to_the_next() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let mut turns = Turns::new();
        assert_eq!(turns.step(start, false), None);
        assert_eq!(turns.step(at(10), true), Some(News::Started));
        // held on for a while
        assert_eq!(turns.step(at(20), true), None);
        assert_eq!(turns.step(at(4_009), false), None);
        assert_eq!(turns.step(at(4_010), false), Some(News::Turn { on: true }));
        assert_eq!(turns.step(at(8_009), false), None);
        assert_eq!(turns.step(at(8_010), false), Some(News::Turn { on: false }));
        assert_eq!(turns.step(at(9_000), true), Some(News::Stopped));
        assert_eq!(turns.step(at(9_010), true), None);
        assert_eq!(turns.step(at(60_000), false), None);
        assert_eq!(turns.step(at(60_010), true), Some(News::Started));
    }
}
