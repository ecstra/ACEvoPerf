//! When the world goes on after a pause, and how long it waited.

use std::time::Duration;

/// How long the world waits at most, whatever the menu's engine is at.
const LONGEST: Duration = Duration::from_secs(1);

/// How long it waits for a driving screen that does not even load. It has
/// loaded after 0.2 s on the reference laptop.
const NO_SCREEN: Duration = Duration::from_millis(500);

/// A frame that stood for the menu's engine no longer than this is one in
/// which nothing was built. Those that are stand for 28 ms and more.
const NOTHING_BUILT: Duration = Duration::from_millis(8);

/// Why the world goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The driving screen is built.
    Built,
    /// None loaded.
    NoScreen,
    /// It took too long.
    TooLong,
}

/// Whether the world goes on, so long after the player did, by whether the
/// driving screen has loaded and by how long the frame stood for the menu.
pub fn is_over(since: Duration, loaded: bool, menu: Duration) -> Option<Reason> {
    if !loaded {
        (since >= NO_SCREEN).then_some(Reason::NoScreen)
    } else if menu < NOTHING_BUILT {
        Some(Reason::Built)
    } else {
        (since >= LONGEST).then_some(Reason::TooLong)
    }
}

/// The session's waits, for the summary at the end of the log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    took: Vec<Duration>,
    /// Those that ended without a driving screen, and too late.
    no_screen: usize,
    too_long: usize,
    /// Those the game ended with a pause or a world of its own.
    forgotten: usize,
}

impl Totals {
    pub const fn new() -> Totals {
        Totals {
            took: Vec::new(),
            no_screen: 0,
            too_long: 0,
            forgotten: 0,
        }
    }

    pub fn over(&mut self, took: Duration, reason: Reason) {
        self.took.push(took);
        match reason {
            Reason::Built => {}
            Reason::NoScreen => self.no_screen += 1,
            Reason::TooLong => self.too_long += 1,
        }
    }

    pub fn forgotten(&mut self) {
        self.forgotten += 1;
    }

    pub fn summary(&self) -> String {
        let mut took = self.took.clone();
        took.sort_unstable();
        let mut parts = Vec::new();
        if let (Some(middle), Some(longest)) = (took.get(took.len() / 2), took.last()) {
            parts.push(format!(
                "the world waited for the driving screen {} times, {:.2} s in the middle and {:.2} s at most",
                took.len(),
                middle.as_secs_f64(),
                longest.as_secs_f64()
            ));
        }
        if self.no_screen > 0 {
            parts.push(format!("{} without a screen", self.no_screen));
        }
        if self.too_long > 0 {
            parts.push(format!("{} for too long", self.too_long));
        }
        if self.forgotten > 0 {
            parts.push(format!(
                "and {} more ended with another pause or world",
                self.forgotten
            ));
        }
        if parts.is_empty() {
            return "the player went on from no pause".to_owned();
        }
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn millis(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// The four ways back of 2026-12-28. Each has when the driving screen had
    /// loaded and its frames, when they ended and how long they stood for the
    /// menu, all from the moment the world went on without the mod.
    #[test]
    fn the_world_goes_on_with_the_first_smooth_frame() {
        for (loaded, frames, on) in [
            (
                190,
                [
                    (43, 0),
                    (72, 0),
                    (236, 143),
                    (340, 80),
                    (410, 54),
                    (454, 28),
                ],
                471,
            ),
            (
                181,
                [
                    (42, 0),
                    (67, 0),
                    (230, 139),
                    (324, 70),
                    (392, 53),
                    (438, 29),
                ],
                454,
            ),
            (
                186,
                [
                    (42, 0),
                    (69, 0),
                    (232, 142),
                    (319, 73),
                    (390, 56),
                    (449, 35),
                ],
                472,
            ),
            (
                188,
                [
                    (42, 0),
                    (68, 0),
                    (224, 144),
                    (310, 72),
                    (393, 58),
                    (450, 40),
                ],
                468,
            ),
        ] {
            for (end, menu) in frames {
                let own = is_over(millis(end), end >= loaded, millis(menu));
                assert_eq!(own, None, "at {end} of {on}");
            }
            assert_eq!(is_over(millis(on), true, millis(4)), Some(Reason::Built));
        }
    }

    #[test]
    fn a_frame_that_stood_for_eight_milliseconds_still_built() {
        assert_eq!(is_over(millis(300), true, millis(8)), None);
        let own = is_over(millis(300), true, Duration::from_micros(7_999));
        assert_eq!(own, Some(Reason::Built));
    }

    #[test]
    fn without_a_driving_screen_the_world_waits_half_a_second() {
        for menu in [0, 200] {
            assert_eq!(is_over(millis(499), false, millis(menu)), None);
            let own = is_over(millis(500), false, millis(menu));
            assert_eq!(own, Some(Reason::NoScreen));
        }
        // one that loads late is still waited for
        assert_eq!(is_over(millis(600), true, millis(50)), None);
    }

    #[test]
    fn the_world_waits_a_second_at_most() {
        assert_eq!(is_over(millis(999), true, millis(100)), None);
        let own = is_over(millis(1_000), true, millis(100));
        assert_eq!(own, Some(Reason::TooLong));
        // a frame that long is the last one, whatever it shows
        let own = is_over(millis(1_200), true, millis(0));
        assert_eq!(own, Some(Reason::Built));
    }

    #[test]
    fn the_summary_says_how_often_and_how_long() {
        let mut totals = Totals::new();
        assert_eq!(totals.summary(), "the player went on from no pause");
        for took in [472, 454, 471] {
            totals.over(millis(took), Reason::Built);
        }
        assert_eq!(
            totals.summary(),
            "the world waited for the driving screen 3 times, 0.47 s in the middle and 0.47 s at most"
        );
        totals.over(millis(500), Reason::NoScreen);
        totals.over(millis(1_010), Reason::TooLong);
        totals.over(millis(1_020), Reason::TooLong);
        totals.forgotten();
        assert_eq!(
            totals.summary(),
            "the world waited for the driving screen 6 times, 0.50 s in the middle and 1.02 s at most, 1 without a screen, 2 for too long, and 1 more ended with another pause or world"
        );
    }
}
