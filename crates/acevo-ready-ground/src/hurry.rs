//! When the laying out of the ground is in a hurry, which is from the making
//! of a ground until all of it was there once.

use std::time::{Duration, Instant};

/// The ground is complete once the game missed no piece for this long. It
/// looks once a frame, and waits for the heights of a further square for up
/// to half a second.
const COMPLETE: Duration = Duration::from_secs(2);

/// The ground's first laying out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hurry {
    /// When the first piece was missing, and when one was last.
    missing: Option<(Instant, Instant)>,
    /// All of it was there once.
    complete: bool,
}

impl Hurry {
    pub const fn new() -> Hurry {
        Hurry {
            missing: None,
            complete: false,
        }
    }

    /// Pieces are missing right now. Whether that is still the first laying
    /// out.
    pub fn hurries(&mut self, now: Instant) -> bool {
        if let Some((first, last)) = self.missing {
            self.complete |= now.saturating_duration_since(last) > COMPLETE;
            if !self.complete {
                self.missing = Some((first, now));
            }
        } else {
            self.missing = Some((now, now));
        }
        !self.complete
    }

    /// How long the first laying out took, once it is over at `now`.
    pub fn took(&self, now: Instant) -> Option<Duration> {
        let (first, last) = self.missing?;
        let over = self.complete || now.saturating_duration_since(last) > COMPLETE;
        over.then(|| last.saturating_duration_since(first))
    }
}

/// The ground there is, and how long those before it took.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grounds {
    pub hurry: Hurry,
    /// In the order they were made.
    took: Vec<Duration>,
}

impl Grounds {
    pub const fn new() -> Grounds {
        Grounds {
            hurry: Hurry::new(),
            took: Vec::new(),
        }
    }

    /// A new ground takes the place of the one there is. One that was left
    /// before it was complete is not counted.
    pub fn made(&mut self, now: Instant) {
        self.took.extend(self.hurry.took(now));
        self.hurry = Hurry::new();
    }

    /// The line for the end of the log.
    pub fn summary(&self, now: Instant) -> String {
        let took: Vec<String> = self
            .took
            .iter()
            .copied()
            .chain(self.hurry.took(now))
            .map(|took| format!("{:.1} s", took.as_secs_f64()))
            .collect();
        if took.is_empty() {
            return "no ground was laid out to its end".to_owned();
        }
        format!(
            "from its first piece to its last a new ground took {}",
            took.join(", ")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_names_each_ground_that_was_complete_in_its_order() {
        let start = Instant::now();
        let mut grounds = Grounds::new();
        assert_eq!(
            grounds.summary(at(start, 0)),
            "no ground was laid out to its end"
        );
        grounds.made(at(start, 0));
        for ms in [100, 1_600] {
            grounds.hurry.hurries(at(start, ms));
        }
        // the second is left while it is laid out
        grounds.made(at(start, 60_000));
        assert!(grounds.hurry.hurries(at(start, 61_000)));
        grounds.made(at(start, 62_000));
        for ms in [70_000, 72_000] {
            assert!(grounds.hurry.hurries(at(start, ms)));
        }
        assert_eq!(
            grounds.summary(at(start, 90_000)),
            "from its first piece to its last a new ground took 1.5 s, 2.0 s"
        );
    }

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn a_new_ground_hurries_until_nothing_was_missing_for_two_seconds() {
        let start = Instant::now();
        let mut hurry = Hurry::new();
        for (ms, hurries) in [
            (0, true),
            (20, true),
            (1_400, true),
            // a square's heights came late, which is no end
            (3_400, true),
            // and this is one
            (5_401, false),
            (5_420, false),
            (90_000, false),
        ] {
            assert_eq!(hurry.hurries(at(start, ms)), hurries, "at {ms}");
        }
    }

    #[test]
    fn the_first_laying_out_took_from_its_first_piece_to_its_last() {
        let start = Instant::now();
        let mut hurry = Hurry::new();
        assert_eq!(hurry.took(at(start, 9_000)), None);
        for ms in [100, 120, 1_500] {
            hurry.hurries(at(start, ms));
        }
        assert_eq!(hurry.took(at(start, 3_500)), None);
        let took = Some(Duration::from_millis(1_400));
        assert_eq!(hurry.took(at(start, 3_501)), took);
        // pieces that are missing while driving change nothing about it
        for ms in [60_000, 60_020] {
            hurry.hurries(at(start, ms));
        }
        assert_eq!(hurry.took(at(start, 60_020)), took);
    }
}
