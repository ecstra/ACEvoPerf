//! Which moment of the physics' own time a frame shows.
//!
//! As long as the physics keeps up that is the frame's own moment, through a
//! short stall too, since the physics catches up behind it. With many cars or
//! a slow processor it does not. The game then skips the time it could not
//! make, once it is ten steps behind, and on a server it stays behind. A
//! picture that goes by the clock runs ahead of such a physics and falls back
//! at each skip. Here it goes by a clock of its own that follows the physics,
//! slows down with it and never goes back.
//!
//! All times are in milliseconds of the physics' time.

/// How far a car goes on by its own speed. The longest stall in three
/// recorded drives was 17.8 ms, and 45 on a car are 2.4 cm off in 99 of 100
/// steps.
const MOST_AHEAD: f64 = 45.0;

/// How far a car goes back. The physics makes a few steps between a frame's
/// moment and the taking of its cars, and many at once where it catches up
/// with a server. A car that brakes hard is 2 cm off after 60.
const MOST_BACK: f64 = 60.0;

/// The game skips 30 ms and more at once. Two numbers of it read in the
/// middle of a step are one step apart, which is no skip.
const SKIP: f64 = 10.0;

/// The physics is too slow for the clock where it is behind by more than
/// this, the ten steps at which the game gives up on it, and for a while
/// after each skip.
const TOO_SLOW: f64 = 30.0;
const STAYS_SLOW: f64 = 1_000.0;

/// How firmly the picture's clock is pulled to the physics, for each
/// millisecond.
const PULL: f64 = 0.006;

/// How much slower and faster than the clock the picture may go while it is
/// pulled, so it never stands or goes back.
const MOST_SLOWER: f64 = 0.95;
const MOST_FASTER: f64 = 0.5;

/// The longest frame that counts as a whole.
const LONGEST_FRAME: f64 = 100.0;

/// The picture's clock is the game's again once it is this close to it.
const SETTLED: f64 = 0.1;

/// A physics that jumps by more than this has been set anew. It never goes
/// back, and makes 300 ms at once at the most.
const SET_ANEW: f64 = 500.0;

/// The picture's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follower {
    /// The last frame's moment.
    now: f64,
    /// How far the clock is ahead of the physics' time the picture shows, and
    /// how much that grows in a millisecond.
    apart: f64,
    drift: f64,
    /// How far the clock is ahead of the physics' time where the physics is
    /// on time. It changes at a skip alone.
    on_time: f64,
    /// The physics' time the last frame's cars are from.
    own: f64,
    /// Until when the physics counts as too slow.
    slow_until: f64,
    /// The picture goes by the game's clock.
    exact: bool,
}

impl Follower {
    /// For the frame at `now`, whose cars are of the step that ends at `end`
    /// and at `own` of the physics' time.
    pub fn start(now: f64, end: f64, own: f64) -> Follower {
        Follower {
            now,
            apart: end - own,
            drift: 0.0,
            on_time: end - own,
            own,
            slow_until: f64::NEG_INFINITY,
            exact: true,
        }
    }

    /// How far on from their step the frame at `now` shows its cars, or none
    /// where the physics or the clock was set anew.
    pub fn shown(&mut self, now: f64, end: f64, own: f64) -> Option<f64> {
        let passed = now - self.now;
        let went = own - self.own;
        if passed < 0.0 || went < -SKIP || (went - passed).abs() > SET_ANEW {
            return None;
        }
        let on_time = end - own;
        if (on_time - self.on_time).abs() > SKIP || now - end > TOO_SLOW {
            self.slow_until = now + STAYS_SLOW;
        }
        self.on_time = on_time;
        self.go_on(now, passed.min(LONGEST_FRAME), own);
        self.now = now;
        self.own = own;
        Some(self.ahead())
    }

    /// How far on from their step the last frame showed its cars.
    pub fn ahead(&self) -> f64 {
        (self.now - self.apart - self.own).clamp(-MOST_BACK, MOST_AHEAD)
    }

    /// Moves the picture's clock on by a frame.
    fn go_on(&mut self, now: f64, passed: f64, own: f64) {
        let slow = self.is_slow(now);
        if self.exact && !slow {
            self.apart = self.on_time;
            return;
        }
        self.exact = false;
        let wanted = if slow { now - own } else { self.on_time };
        // it goes on as it did, and is put right by a part of what that is off
        let went = self.drift * passed;
        let off = wanted - self.apart - went;
        let pull = PULL * passed;
        let more = went + (2.0 * pull).min(1.0) * off;
        self.apart += more.clamp(-MOST_FASTER * passed, MOST_SLOWER * passed);
        self.drift = (self.drift + pull * PULL * off).clamp(0.0, MOST_SLOWER);
        if !slow && (self.on_time - self.apart).abs() < SETTLED {
            (self.apart, self.drift, self.exact) = (self.on_time, 0.0, true);
        }
    }

    /// Whether the physics is too slow for the clock at the frame at `now`.
    pub fn is_slow(&self, now: f64) -> bool {
        now < self.slow_until
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A physics as the game runs it. It makes a step of 3 ms in `takes` of
    /// them, and skips what it is behind once that is over 30 ms, where it
    /// may. A frame takes the cars of the last step that is done.
    struct Physics {
        takes: fn(f64) -> f64,
        skips: bool,
        /// When the step under way is done, when it ends on the clock and the
        /// physics' own time.
        done: f64,
        end: f64,
        own: f64,
    }

    impl Physics {
        fn new(takes: fn(f64) -> f64, skips: bool) -> Physics {
            Physics {
                takes,
                skips,
                done: 0.0,
                end: 0.0,
                own: 0.0,
            }
        }

        /// The end of the last step done by then, on the clock and in the
        /// physics' own time.
        fn at(&mut self, now: f64) -> (f64, f64) {
            loop {
                let starts = self.done.max(self.end);
                let next = starts + (self.takes)(starts);
                if next > now {
                    return (self.end, self.own);
                }
                if self.skips && starts - self.end > 30.0 {
                    self.end = starts;
                }
                self.end += 3.0;
                self.own += 3.0;
                self.done = next;
            }
        }
    }

    /// The physics' time each frame shows, 14 ms apart, from `from` to `to`,
    /// and how far that is ahead of its cars.
    fn pictures(mut physics: Physics, from: f64, to: f64) -> Vec<(f64, f64)> {
        let mut follower: Option<Follower> = None;
        let mut pictures = Vec::new();
        let mut now = 100.0;
        while now < to {
            let (end, own) = physics.at(now);
            let follower = follower.get_or_insert(Follower::start(now, end, own));
            let ahead = follower.shown(now, end, own).unwrap();
            if now >= from {
                pictures.push((own + ahead, ahead));
            }
            now += 14.0;
        }
        pictures
    }

    /// How much of the physics' time goes by from each picture to the next.
    fn steps(pictures: &[(f64, f64)]) -> Vec<f64> {
        pictures
            .windows(2)
            .map(|pair| pair[1].0 - pair[0].0)
            .collect()
    }

    fn least_and_most(all: &[f64]) -> (f64, f64) {
        all.iter()
            .fold((f64::MAX, f64::MIN), |(least, most), &own| {
                (least.min(own), most.max(own))
            })
    }

    #[test]
    fn a_physics_on_time_is_shown_at_the_frame_s_own_moment() {
        for takes in [|_| 0.8, |_| 2.9] {
            let (least, most) =
                least_and_most(&steps(&pictures(Physics::new(takes, true), 100.0, 5_000.0)));
            assert!((least - 14.0).abs() < 1e-6 && (most - 14.0).abs() < 1e-6);
        }
    }

    #[test]
    fn a_stall_it_catches_up_from_does_not_show() {
        // one step takes 20 ms, and those behind it 0.8 each
        let takes = |at: f64| {
            if (1_000.0..1_003.0).contains(&at) {
                20.0
            } else {
                0.8
            }
        };
        let (least, most) =
            least_and_most(&steps(&pictures(Physics::new(takes, true), 100.0, 3_000.0)));
        assert!((least - 14.0).abs() < 1e-6 && (most - 14.0).abs() < 1e-6);
    }

    #[test]
    fn a_physics_too_slow_for_the_clock_is_followed_evenly_and_never_back() {
        // 60, 30 and 10 of 100, with the game's skips and on a server without
        for (takes, goes) in [
            ((|_| 5.0) as fn(f64) -> f64, 0.6),
            (|_| 10.0, 0.3),
            (|_| 30.0, 0.1),
        ] {
            for skips in [true, false] {
                let all = pictures(Physics::new(takes, skips), 100.0, 12_000.0);
                let (least, _) = least_and_most(&steps(&all));
                assert!(least >= 0.0, "{goes} {skips} goes back by {least}");
                let later = &all[150..];
                let wanted = 14.0 * goes;
                let (least, most) = least_and_most(&steps(later));
                assert!(
                    least > wanted * 0.85 - 0.3 && most < wanted * 1.15 + 0.3,
                    "{goes} {skips} goes on by {least} to {most} for {wanted}"
                );
                // and it stays close to where the physics is
                let ahead: Vec<f64> = later.iter().map(|picture| picture.1).collect();
                let (least, most) = least_and_most(&ahead);
                assert!(least > -8.0 && most < 8.0, "{goes} {skips} {least} {most}");
            }
        }
    }

    #[test]
    fn a_single_skip_slows_the_picture_and_it_is_exact_again_after() {
        // one step takes 60 ms, which the game skips
        let takes = |at: f64| {
            if (1_000.0..1_003.0).contains(&at) {
                60.0
            } else {
                0.8
            }
        };
        let all = pictures(Physics::new(takes, true), 100.0, 4_000.0);
        let steps = steps(&all);
        let (least, most) = least_and_most(&steps);
        assert!(least >= 0.0, "goes back by {least}");
        assert!(most <= 14.0 * 1.5 + 1e-6, "leaps by {most}");
        assert!(steps[200..].iter().all(|step| (step - 14.0).abs() < 1e-6));
    }

    #[test]
    fn a_server_s_physics_that_catches_up_is_followed_without_a_leap() {
        // a little too slow for two seconds, and quick again after
        let takes = |at: f64| {
            if (1_000.0..3_000.0).contains(&at) {
                3.08
            } else {
                0.8
            }
        };
        let steps = steps(&pictures(Physics::new(takes, false), 100.0, 9_000.0));
        let (least, most) = least_and_most(&steps);
        assert!(least >= 0.0 && most <= 21.0 + 1e-6, "{least} to {most}");
        assert!(steps[500..].iter().all(|step| (step - 14.0).abs() < 1e-6));
    }

    #[test]
    fn a_physics_or_a_clock_set_anew_starts_over() {
        let started = Follower::start(1_000.0, 1_001.0, 601.0);
        for (now, end, own) in [
            // the clock goes back, and a new world's physics starts at nought
            (999.0, 1_001.0, 601.0),
            (1_014.0, 1_015.0, 3.0),
            (1_014.0, 1_015.0, 590.9),
            // it leaps ahead, and the game itself stood still for long
            (1_014.0, 1_015.0, 1_115.1),
            (1_510.0, 1_015.0, 604.0),
        ] {
            assert_eq!({ started }.shown(now, end, own), None, "{now} {own}");
        }
        let ahead = { started }.shown(1_014.0, 1_015.0, 615.0).unwrap();
        assert!((ahead + 1.0).abs() < 1e-9);
        assert!((started.ahead() + 1.0).abs() < 1e-9);
        for (now, end, own) in [
            (1_000.0, 1_001.0, 601.0),
            (1_014.0, 1_015.0, 591.0),
            (1_014.0, 1_015.0, 1_115.0),
            (1_500.0, 1_501.0, 604.0),
        ] {
            assert_ne!({ started }.shown(now, end, own), None, "{now} {own}");
        }
    }

    #[test]
    fn the_picture_is_exact_again_once_it_is_close_to_the_clock_and_no_sooner() {
        // a physics on time, and a picture that much behind it
        let behind = |behind: f64, slow_until: f64| {
            let mut follower = Follower {
                apart: 400.0 + behind,
                slow_until,
                exact: false,
                ..Follower::start(1_000.0, 1_000.0, 600.0)
            };
            let ahead = follower.shown(1_014.0, 1_014.0, 614.0).unwrap();
            (follower.exact, ahead)
        };
        let (exact, ahead) = behind(1.0, 0.0);
        assert!(!exact && ahead < -0.5, "{ahead}");
        assert_eq!(behind(0.05, 0.0), (true, 0.0));
        // not while the physics counts as too slow
        assert!(!behind(0.05, 2_000.0).0);
        // a tenth of a millisecond is not close yet
        let mut follower = Follower {
            apart: 0.0,
            exact: false,
            ..Follower::start(SETTLED, SETTLED, 0.0)
        };
        follower.shown(SETTLED, SETTLED, 0.0).unwrap();
        assert!(!follower.exact);
    }

    #[test]
    fn a_number_read_in_the_middle_of_a_step_is_no_skip() {
        let mut follower = Follower::start(1_000.0, 1_001.0, 601.0);
        for (now, end, own) in [
            (1_014.0, 1_016.0, 619.0),
            (1_028.0, 1_028.0, 628.0),
            (1_042.0, 1_043.0, 640.0),
        ] {
            let ahead = follower.shown(now, end, own).unwrap();
            assert!((ahead - (now - end)).abs() < 1e-9, "{now}");
            assert!(!follower.is_slow(now));
        }
    }

    #[test]
    fn a_skip_counts_from_the_first_cars_behind_it() {
        let mut follower = Follower::start(1_000.0, 1_001.0, 601.0);
        // 10 ms are none, and neither is a step that ends 30 ms ago
        for (now, end, own) in [(1_034.0, 1_004.0, 604.0), (1_035.0, 1_017.0, 607.0)] {
            follower.shown(now, end, own).unwrap();
            assert!(!follower.is_slow(now), "{now}");
        }
        // and these are the first behind a skip of 40
        let ahead = follower.shown(1_048.0, 1_050.0, 610.0).unwrap();
        assert!((0.0..=45.0).contains(&ahead), "{ahead}");
        assert!(follower.is_slow(2_047.9) && !follower.is_slow(2_048.0));
    }

    #[test]
    fn a_step_that_ended_over_30_ms_ago_makes_the_physics_slow() {
        let mut follower = Follower::start(1_000.0, 1_001.0, 601.0);
        follower.shown(1_031.1, 1_001.0, 601.0).unwrap();
        assert!(follower.is_slow(1_031.1) && !follower.is_slow(2_031.1));
    }
}
