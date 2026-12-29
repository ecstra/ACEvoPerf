//! How long the physics' thread may sleep before its next step. A sleep ends
//! a little later than asked, by an amount that changes with the machine and
//! what else runs on it. So the thread wakes early by what the last sleeps
//! ran over, and the rest of the wait goes by in the game's own loop.

/// The least and the most the thread wakes before a step, in milliseconds.
const LEAST_EARLY: f64 = 0.2;
const MOST_EARLY: f64 = 1.5;

/// How early it wakes before any sleep was seen.
const FIRST_EARLY: f64 = 0.8;

/// What is added to how far a sleep ran over.
const SPARE: f64 = 0.1;

/// How much of the way to a shorter margin one sleep goes. A longer one is
/// taken at once.
const SETTLES: f64 = 0.005;

/// The shortest sleep worth it and the longest, in milliseconds. The longest
/// keeps the end of the game from waiting.
const SHORTEST: f64 = 0.3;
const LONGEST: f64 = 5.0;

/// How many sleeps are looked at together, and how many of them may end
/// behind their step before the thread stops sleeping.
const WINDOW: u32 = 2_000;
const MOST_LATE: u32 = 40;

/// The sleeps so far.
#[derive(Clone, Copy, Debug)]
pub struct Naps {
    early: f64,
    /// The sleeps of the window under way and the late ones among them.
    seen: u32,
    seen_late: u32,
    stands_down: bool,
    pub steps: u64,
    pub naps: u64,
    /// The sleeps that ended behind their step.
    pub late: u64,
    /// How long the thread slept in all, in milliseconds.
    pub slept: f64,
    /// The steps that started over a tenth of a millisecond behind their
    /// time, slept or not, and the most any did.
    pub behind: u64,
    pub most_behind: f64,
}

impl Naps {
    #[must_use]
    pub const fn new() -> Naps {
        Naps {
            early: FIRST_EARLY,
            seen: 0,
            seen_late: 0,
            stands_down: false,
            steps: 0,
            naps: 0,
            late: 0,
            slept: 0.0,
            behind: 0,
            most_behind: 0.0,
        }
    }

    /// How long to sleep where the next step is due in `left` milliseconds.
    #[must_use]
    pub fn plan(&self, left: f64) -> Option<f64> {
        let nap = (left - self.early).min(LONGEST);
        (!self.stands_down && nap >= SHORTEST).then_some(nap)
    }

    /// A sleep of `asked` took `took` and ended `left` before its step.
    /// Answers whether the thread stops sleeping from here on.
    pub fn woke(&mut self, asked: f64, took: f64, left: f64) -> bool {
        self.naps += 1;
        self.slept += took;
        let wanted = (took - asked + SPARE).clamp(LEAST_EARLY, MOST_EARLY);
        self.early = wanted.max(self.early + (wanted - self.early) * SETTLES);
        let late = left < 0.0;
        self.late += u64::from(late);
        self.seen += 1;
        self.seen_late += u32::from(late);
        if self.seen_late > MOST_LATE {
            self.stands_down = true;
            return true;
        }
        if self.seen == WINDOW {
            (self.seen, self.seen_late) = (0, 0);
        }
        false
    }

    /// A step starts `late` milliseconds behind its time.
    pub fn starts(&mut self, late: f64) {
        /// What a step may be behind before it counts, in milliseconds.
        const ON_TIME: f64 = 0.1;
        self.steps += 1;
        self.behind += u64::from(late > ON_TIME);
        self.most_behind = self.most_behind.max(late);
    }

    /// Whether the thread stopped sleeping.
    #[must_use]
    pub fn stands_down(&self) -> bool {
        self.stands_down
    }
}

impl Default for Naps {
    fn default() -> Naps {
        Naps::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(own: Option<f64>, wanted: f64) {
        assert!((own.unwrap() - wanted).abs() < 1e-9, "{own:?} {wanted}");
    }

    #[test]
    fn a_sleep_ends_early_by_what_the_last_one_ran_over() {
        let mut naps = Naps::new();
        near(naps.plan(2.2), 1.4);
        // one that ran over by 1.0 asks for 1.1 at once
        assert!(!naps.woke(1.0, 2.0, 0.2));
        near(naps.plan(2.2), 1.1);
        // one that ran over by nothing takes the margin down slowly
        assert!(!naps.woke(1.1, 1.1, 1.1));
        near(naps.plan(2.2), 2.2 - (1.1 - 0.9 * 0.005));
        for _ in 0..5_000 {
            naps.woke(1.0, 1.0, 1.0);
        }
        near(naps.plan(2.2), 2.0);
        // and never beyond a time and a half
        naps.woke(1.0, 9.0, 0.1);
        near(naps.plan(2.2), 0.7);
    }

    #[test]
    fn a_wait_too_short_is_left_to_the_game_and_a_long_one_is_cut() {
        let naps = Naps::new();
        assert_eq!(naps.plan(1.09), None);
        near(naps.plan(1.11), 0.31);
        near(naps.plan(5.7), 4.9);
        near(naps.plan(60.0), 5.0);
        assert_eq!(naps.plan(-3.0), None);
    }

    #[test]
    fn too_many_late_sleeps_end_it_for_good() {
        let mut naps = Naps::new();
        // two in a hundred are borne for ever
        for sleep in 0..10_000 {
            let left = if sleep % 50 == 0 { -0.1 } else { 0.3 };
            assert!(!naps.woke(1.0, 1.1, left), "{sleep}");
        }
        assert_eq!((naps.naps, naps.late), (10_000, 200));
        assert!((naps.slept - 11_000.0).abs() < 1e-6);
        for late in 1..=40 {
            assert!(!naps.woke(1.0, 1.1, -0.1), "{late}");
        }
        assert!(!naps.stands_down());
        assert!(naps.woke(1.0, 1.1, -0.1));
        assert!(naps.stands_down());
        assert_eq!(naps.plan(2.9), None);
    }

    #[test]
    fn a_sleep_that_ends_on_the_step_s_moment_is_not_late() {
        let mut naps = Naps::new();
        naps.woke(1.0, 1.1, 0.0);
        assert_eq!(naps.late, 0);
    }

    #[test]
    fn steps_count_as_behind_past_a_tenth() {
        let mut naps = Naps::new();
        for late in [0.0, 0.1, 0.11, 3.5, 0.2] {
            naps.starts(late);
        }
        assert_eq!((naps.steps, naps.behind), (5, 3));
        assert!((naps.most_behind - 3.5).abs() < 1e-12);
    }
}
