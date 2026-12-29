//! One key that holds the fix under test against the game's own way. In a
//! drive the two take turns. In a replay, which can stand still, there are
//! pictures of the same moments too.

use std::time::Instant;

use crate::bench::pairs::{Answer, Pairs};
use crate::bench::turns::Turns;
use crate::hook::replays::Playing;

/// The key and what of the two is under way.
#[derive(Debug, Default)]
pub struct WithAndWithout {
    held: bool,
    turns: Turns,
    pairs: Pairs,
}

impl WithAndWithout {
    #[must_use]
    pub const fn new() -> WithAndWithout {
        WithAndWithout {
            held: false,
            turns: Turns::new(),
            pairs: Pairs::new(),
        }
    }

    /// Looks at the key, the replay and the loads still open, once a frame.
    /// What has started goes on until it is over or the key is pressed again,
    /// whether a replay plays by then or not.
    pub fn step(
        &mut self,
        now: Instant,
        held: bool,
        playing: Option<Playing>,
        open: Option<u32>,
    ) -> Answer {
        let pressed = held && !self.held;
        self.held = held;
        if !self.turns.is_over() || (self.pairs.is_over() && playing.is_none()) {
            return Answer {
                turn: self.turns.step(now, pressed),
                ..Answer::NOTHING
            };
        }
        self.pairs.step(now, pressed, playing, open)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::bench::{pairs, turns};

    const REPLAY: Option<Playing> = Some(Playing {
        at: 1.0,
        length: 30.0,
    });

    /// The key pressed for some frames and let go again, a tenth of a second
    /// apart, and what the first of them answers. The others say nothing.
    fn press(key: &mut WithAndWithout, now: &mut Instant, playing: Option<Playing>) -> Answer {
        let first = key.step(*now, true, playing, Some(9));
        for held in [true, true, false] {
            *now += Duration::from_millis(100);
            let answer = key.step(*now, held, playing, Some(9));
            assert_eq!((answer.turn, answer.news), (None, None));
        }
        first
    }

    #[test]
    fn a_drive_has_turns_from_one_press_to_the_next() {
        let mut key = WithAndWithout::default();
        let mut now = Instant::now();
        assert_eq!(key.step(now, false, None, None), Answer::NOTHING);
        let started = press(&mut key, &mut now, None);
        assert_eq!(started.turn, Some(turns::News::Started));
        now += Duration::from_secs(4);
        let turned = key.step(now, false, None, None).turn;
        assert_eq!(turned, Some(turns::News::Turn { on: true }));
        let stopped = press(&mut key, &mut now, None);
        assert_eq!(stopped.turn, Some(turns::News::Stopped));
    }

    #[test]
    fn a_replay_has_pictures_too() {
        let mut key = WithAndWithout::new();
        let mut now = Instant::now();
        let started = press(&mut key, &mut now, REPLAY);
        let moments = pairs::News::Started { moments: 2 };
        assert_eq!((started.turn, started.news), (None, Some(moments)));
        // the replay is left, and its key ends nothing twice
        let left = key.step(now, false, None, Some(9));
        assert_eq!(left.news, Some(pairs::News::Stopped));
        let again = press(&mut key, &mut now, None);
        assert_eq!(again.turn, Some(turns::News::Started));
    }

    #[test]
    fn turns_of_a_drive_are_ended_in_a_replay_and_start_nothing_there() {
        let mut key = WithAndWithout::new();
        let mut now = Instant::now();
        press(&mut key, &mut now, None);
        let stopped = press(&mut key, &mut now, REPLAY);
        assert_eq!(stopped.turn, Some(turns::News::Stopped));
        assert_eq!(stopped.news, None);
        let started = press(&mut key, &mut now, REPLAY);
        assert!(matches!(started.news, Some(pairs::News::Started { .. })));
    }
}
