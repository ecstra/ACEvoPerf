//! Turns the check of single triangles off and on again every few seconds. Two
//! drives never go through the same, and within one drive the seconds next to
//! each other do. So the frames of each turn, held against those of the turns
//! beside it, say what the check wins, and the driver sees at once whether
//! anything in the picture changes with it.

use std::time::{Duration, Instant};

/// How long a turn lasts for what shows in the very next frame.
const TURN: Duration = Duration::from_secs(4);

/// What a frame has to say about the turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// The turns start, with the check off.
    Started,
    /// The next turn, with the check on or off.
    Turn { on: bool },
    /// The replay stands for pictures, so what comes belongs to no turn.
    Waits,
    /// The key was pressed again, and the check is on for good.
    Stopped,
}

/// The key and the turn under way.
#[derive(Debug)]
pub struct Turns {
    lasts: Duration,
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
        Turns::of(TURN)
    }

    /// Turns that last this long, for what takes seconds to show.
    #[must_use]
    pub const fn of(lasts: Duration) -> Turns {
        Turns {
            lasts,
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
        if now.saturating_duration_since(turn.since) < self.lasts {
            return None;
        }
        self.go_on(now)
    }

    /// Starts the next turn at once, where they have started.
    pub fn go_on(&mut self, now: Instant) -> Option<News> {
        let turn = self.turn.as_mut()?;
        *turn = Turn {
            since: now,
            on: !turn.on,
        };
        Some(News::Turn { on: turn.on })
    }
}

impl Default for Turns {
    fn default() -> Turns {
        Turns::new()
    }
}

/// Keys that turn something off with one press and on with the next.
#[derive(Debug)]
pub struct Switch {
    held: bool,
    on: bool,
}

impl Switch {
    /// One that is on.
    #[must_use]
    pub const fn new() -> Switch {
        Switch {
            held: false,
            on: true,
        }
    }

    /// Looks at the keys once a frame, and answers what a press made of it.
    pub fn step(&mut self, held: bool) -> Option<bool> {
        let pressed = held && !self.held;
        self.held = held;
        if !pressed {
            return None;
        }
        self.on = !self.on;
        Some(self.on)
    }
}

impl Default for Switch {
    fn default() -> Switch {
        Switch::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_goes_over_once_for_each_press() {
        let mut switch = Switch::default();
        let told: Vec<_> = [false, true, true, false, false, true, false, true]
            .into_iter()
            .map(|held| switch.step(held))
            .collect();
        let (off, on) = (Some(false), Some(true));
        assert_eq!(told, [None, off, None, None, None, on, None, off]);
    }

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

    #[test]
    fn a_turn_lasts_as_long_as_it_is_told_to() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let mut turns = Turns::of(Duration::from_secs(20));
        assert_eq!(turns.step(start, true), Some(News::Started));
        assert_eq!(turns.step(at(19_999), false), None);
        assert_eq!(turns.step(at(20_000), false), Some(News::Turn { on: true }));
        assert_eq!(turns.step(at(39_999), false), None);
    }
}
