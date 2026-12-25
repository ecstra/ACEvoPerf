//! Which moment each frame shows, how long that makes the frame before, and
//! how far the physics' cars are from it.

use acevo_hook::frame_moment::{Frame, Step};

/// The longest a frame counts for in the game, in seconds. One that takes
/// longer keeps the time the game has for it.
const LONGEST_FRAME: f32 = 0.2;

/// The longest step of the physics that is taken for one, in milliseconds.
/// The game's own are 3.
const LONGEST_STEP: f64 = 20.0;

/// The moments of the session's frames, and what its summary says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moments {
    /// The moment of the frame under way, on the game's clock.
    now: Option<f64>,
    /// Frames whose cars were moved.
    moved: u32,
    /// How far, either way, in milliseconds.
    sum: f64,
    most: f64,
    /// Frames for which the physics was behind by more than a step.
    behind: u32,
}

impl Moments {
    pub const fn new() -> Moments {
        Moments {
            now: None,
            moved: 0,
            sum: 0.0,
            most: 0.0,
            behind: 0,
        }
    }

    /// A frame's wait is over and its moment stands. Gives how long the
    /// frame before took from its own moment to this one, in seconds, or
    /// none where the game's time for it stays.
    pub fn frame(&mut self, frame: Frame) -> Option<f32> {
        let before = self.now.replace(frame.now)?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the game keeps this time as f32, and one too long is left out below"
        )]
        let took = ((frame.now - before) / 1_000.0) as f32;
        let counts = |took: f32| took > 0.0 && took < LONGEST_FRAME;
        (!frame.evened && counts(frame.took) && counts(took)).then_some(took)
    }

    /// How far the cars of `step` are from the frame's moment, in seconds
    /// of the physics' time, by a step at most, or none where that cannot be
    /// said.
    pub fn step(&mut self, step: Step) -> Option<f64> {
        let length = f64::from(step.length);
        let ahead = (self.now? - step.end) * step.rate;
        let known = length > 0.0 && length <= LONGEST_STEP && step.rate > 0.0;
        if !known || !ahead.is_finite() {
            return None;
        }
        let moved = ahead.clamp(-length, length);
        self.moved = self.moved.saturating_add(1);
        self.sum += moved.abs();
        self.most = self.most.max(moved.abs());
        if ahead > length {
            self.behind = self.behind.saturating_add(1);
        }
        Some(moved / 1_000.0)
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        if self.moved == 0 {
            return "no frame took cars from the physics".to_owned();
        }
        format!(
            "{} frames showed their own moment, {:.2} ms from the physics' last step on average and {:.2} at most, and the physics was behind in {} of them",
            self.moved,
            self.sum / f64::from(self.moved),
            self.most,
            self.behind
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(now: f64, took: f32) -> Frame {
        Frame {
            now,
            took,
            evened: false,
        }
    }

    fn step(end: f64) -> Step {
        Step {
            end,
            length: 3.0,
            rate: 1.0,
        }
    }

    fn close(left: Option<f64>, right: f64) -> bool {
        left.is_some_and(|left| (left - right).abs() < 1e-9)
    }

    #[test]
    fn a_frame_took_from_the_moment_before_to_its_own() {
        let mut moments = Moments::new();
        // the game's own times are from before its wait, 1 and 6 ms long here
        assert_eq!(moments.frame(frame(1_001.0, 0.016)), None);
        assert_eq!(moments.frame(frame(1_020.0, 0.014)), Some(0.019));
        assert_eq!(moments.frame(frame(1_030.0, 0.015)), Some(0.010));
    }

    #[test]
    fn times_said_anew_add_up_to_the_time_that_went_by() {
        let mut moments = Moments::new();
        let nows = [0.0, 13.7, 31.2, 40.0, 57.9, 71.0, 80.3];
        let said: f32 = nows
            .into_iter()
            .filter_map(|now| moments.frame(frame(now, 0.013)))
            .sum();
        assert!((said - 0.0803).abs() < 1e-6, "{said}");
    }

    #[test]
    fn a_frame_the_game_evens_out_or_cuts_short_keeps_its_time() {
        let evened = Frame {
            evened: true,
            ..frame(1_015.0, 0.014)
        };
        for (second, said) in [
            (evened, None),
            // one the game counts as its longest, and one longer than that
            (frame(1_150.0, 0.2), None),
            (frame(1_200.0, 0.19), None),
            (frame(1_199.0, 0.19), Some(0.199)),
            // a clock that stands still or goes back
            (frame(1_000.0, 0.014), None),
            (frame(990.0, 0.014), None),
            (frame(f64::NAN, 0.014), None),
        ] {
            let mut moments = Moments::new();
            moments.frame(frame(1_000.0, 0.016));
            assert_eq!(moments.frame(second), said, "{second:?}");
        }
        // the frame after goes on from the moment of the one that kept its time
        let mut moments = Moments::new();
        moments.frame(frame(1_000.0, 0.016));
        moments.frame(evened);
        assert_eq!(moments.frame(frame(1_028.0, 0.014)), Some(0.013));
    }

    #[test]
    fn the_cars_are_moved_from_their_step_s_end_to_the_moment() {
        let mut moments = Moments::new();
        assert_eq!(moments.step(step(1_000.0)), None, "no frame yet");
        moments.frame(frame(1_000.0, 0.016));
        for (end, seconds) in [
            (1_000.0, 0.0),
            // the step ends 2 ms after the moment, and has ended 1 ms before it
            (1_002.0, -0.002),
            (999.0, 0.001),
            // a step at most either way, also where the physics stands
            (1_003.0, -0.003),
            (1_004.0, -0.003),
            (997.0, 0.003),
            (980.0, 0.003),
            (0.0, 0.003),
        ] {
            assert!(close(moments.step(step(end)), seconds), "ends at {end}");
        }
    }

    #[test]
    fn slow_motion_counts_in_the_physics_own_time() {
        let mut moments = Moments::new();
        moments.frame(frame(1_000.0, 0.016));
        let slow = |end, rate| Step { rate, ..step(end) };
        // at a quarter of the speed a step of 3 ms takes 12 ms of the clock
        assert!(close(moments.step(slow(1_008.0, 0.25)), -0.002));
        assert!(close(moments.step(slow(1_020.0, 0.25)), -0.003));
        assert!(close(moments.step(slow(1_001.0, 2.0)), -0.002));
        for rate in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(moments.step(slow(1_001.0, rate)), None, "{rate}");
        }
    }

    #[test]
    fn a_step_that_is_none_moves_nothing() {
        let mut moments = Moments::new();
        moments.frame(frame(1_000.0, 0.016));
        for length in [0.0, -3.0, 20.5, f32::NAN, f32::INFINITY] {
            let odd = Step {
                length,
                ..step(1_001.0)
            };
            assert_eq!(moments.step(odd), None, "{length}");
        }
        let longest = Step {
            length: 20.0,
            ..step(1_015.0)
        };
        assert!(close(moments.step(longest), -0.015));
        assert_eq!(moments.step(step(f64::NAN)), None);
    }

    #[test]
    fn the_physics_is_behind_once_its_step_is_over_by_more_than_one() {
        for (end, behind) in [(997.0, "in 0 of them"), (996.9, "in 1 of them")] {
            let mut moments = Moments::new();
            moments.frame(frame(1_000.0, 0.016));
            moments.step(step(end));
            assert!(moments.summary().ends_with(behind), "ends at {end}");
        }
    }

    #[test]
    fn the_summary_says_how_far_and_how_often_the_physics_was_behind() {
        let mut moments = Moments::new();
        assert_eq!(moments.summary(), "no frame took cars from the physics");
        for (now, end) in [(100.0, 102.0), (114.0, 113.0), (130.0, 126.0)] {
            moments.frame(frame(now, 0.015));
            moments.step(step(end));
        }
        assert_eq!(
            moments.summary(),
            "3 frames showed their own moment, 2.00 ms from the physics' last step on average and 3.00 at most, and the physics was behind in 1 of them"
        );
    }
}
