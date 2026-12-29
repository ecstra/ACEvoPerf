//! When the game is asked to save the drive it recorded, from the key and
//! from what the game's recorder holds on each frame.

use std::time::{Duration, Instant};

use crate::hook::replays::{Recording, Wish};

/// How long the game gets to take a save up. It tries on every frame and
/// writes a line in its log each time its recorder is not ready, so a save it
/// never takes up is taken back.
const PATIENCE: Duration = Duration::from_secs(5);

/// What a frame has to say about the save.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// The game is asked to save this many seconds.
    Asked { seconds: f64 },
    /// The key was pressed with nothing recorded.
    NothingRecorded,
    /// The key was pressed while the game has a save of its own to do.
    AlreadyAsked,
    /// The game tried the save.
    TakenUp,
    /// The game did not try it in time.
    TakenBack,
}

/// The key and the save under way.
#[derive(Debug, Default)]
pub struct SaveKey {
    held: bool,
    asked: Option<Instant>,
}

impl SaveKey {
    #[must_use]
    pub const fn new() -> SaveKey {
        SaveKey {
            held: false,
            asked: None,
        }
    }

    /// Looks at the key and the recorder once a frame.
    pub fn step(
        &mut self,
        now: Instant,
        held: bool,
        recording: &Recording,
    ) -> (Wish, Option<News>) {
        let pressed = held && !self.held;
        self.held = held;
        if let Some(asked) = self.asked {
            if !recording.save_asked {
                self.asked = None;
                return (Wish::Nothing, Some(News::TakenUp));
            }
            if now.saturating_duration_since(asked) >= PATIENCE {
                self.asked = None;
                return (Wish::TakeBack, Some(News::TakenBack));
            }
            return (Wish::Nothing, None);
        }
        if !pressed {
            return (Wish::Nothing, None);
        }
        if recording.save_asked {
            return (Wish::Nothing, Some(News::AlreadyAsked));
        }
        let Some(seconds) = recording.seconds else {
            return (Wish::Nothing, Some(News::NothingRecorded));
        };
        self.asked = Some(now);
        (Wish::Save, Some(News::Asked { seconds }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READY: Recording = Recording {
        seconds: Some(125.5),
        save_asked: false,
    };
    const WAITING: Recording = Recording {
        seconds: Some(125.5),
        save_asked: true,
    };
    const EMPTY: Recording = Recording {
        seconds: None,
        save_asked: false,
    };

    fn after(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    #[test]
    fn a_press_asks_for_one_save_however_long_the_key_is_held() {
        let start = Instant::now();
        let mut key = SaveKey::new();
        assert_eq!(key.step(start, false, &READY), (Wish::Nothing, None));
        assert_eq!(
            key.step(after(start, 16), true, &READY),
            (Wish::Save, Some(News::Asked { seconds: 125.5 }))
        );
        assert_eq!(
            key.step(after(start, 32), true, &READY),
            (Wish::Nothing, Some(News::TakenUp))
        );
        assert_eq!(
            key.step(after(start, 48), true, &READY),
            (Wish::Nothing, None)
        );
    }

    #[test]
    fn the_key_saves_again_once_it_was_let_go() {
        let start = Instant::now();
        let mut key = SaveKey::new();
        key.step(start, true, &READY);
        key.step(after(start, 16), false, &READY);
        assert_eq!(
            key.step(after(start, 32), true, &READY),
            (Wish::Save, Some(News::Asked { seconds: 125.5 }))
        );
    }

    #[test]
    fn a_press_with_nothing_recorded_only_says_so() {
        let start = Instant::now();
        let mut key = SaveKey::new();
        assert_eq!(
            key.step(start, true, &EMPTY),
            (Wish::Nothing, Some(News::NothingRecorded))
        );
        assert_eq!(
            key.step(after(start, 16), true, &EMPTY),
            (Wish::Nothing, None)
        );
    }

    #[test]
    fn a_save_of_the_game_s_own_is_left_alone() {
        let start = Instant::now();
        let mut key = SaveKey::new();
        assert_eq!(
            key.step(start, true, &WAITING),
            (Wish::Nothing, Some(News::AlreadyAsked))
        );
        assert_eq!(
            key.step(after(start, 60_000), false, &WAITING),
            (Wish::Nothing, None)
        );
    }

    #[test]
    fn a_save_the_game_never_takes_up_is_taken_back_after_5_s() {
        let start = Instant::now();
        let mut key = SaveKey::new();
        key.step(start, true, &READY);
        assert_eq!(
            key.step(after(start, 4_999), false, &WAITING),
            (Wish::Nothing, None)
        );
        assert_eq!(
            key.step(after(start, 5_000), false, &WAITING),
            (Wish::TakeBack, Some(News::TakenBack))
        );
        assert_eq!(
            key.step(after(start, 5_016), false, &READY),
            (Wish::Nothing, None)
        );
    }

    #[test]
    fn a_press_while_a_save_waits_asks_for_no_second_one() {
        let start = Instant::now();
        let mut key = SaveKey::new();
        key.step(start, true, &READY);
        key.step(after(start, 16), false, &WAITING);
        assert_eq!(
            key.step(after(start, 32), true, &WAITING),
            (Wish::Nothing, None)
        );
    }
}
