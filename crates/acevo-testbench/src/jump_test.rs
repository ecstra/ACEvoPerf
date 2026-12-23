//! The jump test (BUG-015). A graphics card fault came as a replay was
//! jumped about in by hand. Here the testbench jumps, to the same places at
//! the same pace each time, so a launch with the fixes and one without them
//! go through the same.

use std::time::{Duration, Instant};

use acevo_hook::replays::Playing;

/// How many jumps a test makes.
pub const JUMPS: u32 = 30;

/// Every third jump follows the one before it after this long, as one of
/// the two came by hand when the card faulted. Any other waits until the
/// world around the last one is loaded.
const FOLLOWS_AFTER: Duration = Duration::from_millis(800);

/// The least and the most a jump waits for the loads of the last one.
const SHORTEST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(45);

/// The wait where nobody can say how many loads are open.
const BLIND_WAIT: Duration = Duration::from_secs(15);

/// The world is loaded once no more loads than this were open for a second.
/// A few come and go in it at any time.
const FEW_LOADS: u32 = 20;
const QUIET_FOR: Duration = Duration::from_secs(1);

/// The share of the replay the places lie in. It ends early, since the
/// replay plays on while the world loads, and starts over at its end.
const FIRST_PLACE: f64 = 0.02;
const LAST_PLACE: f64 = 0.70;

/// How close to its end the replay may play before the next jump comes
/// whatever is still open, in seconds.
const NEAR_THE_END: f64 = 3.0;

/// What a frame has to say about the test.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// The test starts in a replay this many seconds long.
    Started { length: f64 },
    /// The key was pressed with no replay playing.
    NoReplay,
    /// A jump, counted from 1, to this second. The last one was so long ago
    /// and had this many loads still open.
    Jump {
        number: u32,
        to: f64,
        waited: Duration,
        open: Option<u32>,
    },
    /// The key was pressed again or the replay was left.
    Stopped { jumps: u32 },
    /// Every jump was made and the world loaded after the last.
    Done { jumps: u32 },
}

/// The key and the test under way.
#[derive(Debug, Default)]
pub struct JumpTest {
    held: bool,
    run: Option<Run>,
}

#[derive(Debug)]
struct Run {
    jumps: u32,
    last: Instant,
    quiet_since: Option<Instant>,
}

impl JumpTest {
    #[must_use]
    pub const fn new() -> JumpTest {
        JumpTest {
            held: false,
            run: None,
        }
    }

    /// Looks at the key, the replay and the loads still open once a frame,
    /// and answers the second to jump to now.
    pub fn step(
        &mut self,
        now: Instant,
        held: bool,
        playing: Option<Playing>,
        open: Option<u32>,
    ) -> (Option<f64>, Option<News>) {
        let pressed = held && !self.held;
        self.held = held;
        let Some(run) = &mut self.run else {
            if !pressed {
                return (None, None);
            }
            let Some(playing) = playing else {
                return (None, Some(News::NoReplay));
            };
            self.run = Some(Run {
                jumps: 0,
                last: now,
                quiet_since: None,
            });
            return (
                None,
                Some(News::Started {
                    length: playing.length,
                }),
            );
        };
        let jumps = run.jumps;
        let Some(playing) = playing.filter(|_| !pressed) else {
            self.run = None;
            return (None, Some(News::Stopped { jumps }));
        };
        if !run.is_due(now, playing, open) {
            return (None, None);
        }
        if jumps == JUMPS {
            self.run = None;
            return (None, Some(News::Done { jumps }));
        }
        let to = place(jumps) * playing.length;
        let waited = now.saturating_duration_since(run.last);
        let number = jumps.saturating_add(1);
        *run = Run {
            jumps: number,
            last: now,
            quiet_since: None,
        };
        (
            Some(to),
            Some(News::Jump {
                number,
                to,
                waited,
                open,
            }),
        )
    }
}

impl Run {
    /// Whether the next jump comes now, or the end after the last one.
    fn is_due(&mut self, now: Instant, playing: Playing, open: Option<u32>) -> bool {
        let waited = now.saturating_duration_since(self.last);
        let next = self.jumps.saturating_add(1);
        if next <= JUMPS && next.is_multiple_of(3) {
            return waited >= FOLLOWS_AFTER;
        }
        if waited >= LONGEST_WAIT || playing.length - playing.at <= NEAR_THE_END {
            return true;
        }
        let Some(open) = open else {
            return waited >= BLIND_WAIT;
        };
        if open > FEW_LOADS {
            self.quiet_since = None;
            return false;
        }
        let quiet = now.saturating_duration_since(*self.quiet_since.get_or_insert(now));
        waited >= SHORTEST_WAIT && quiet >= QUIET_FOR
    }
}

/// Where in a replay the jump with this number goes, counted from 0, as a
/// share of its length. Steps back by the smaller part of the golden section
/// reach every part in time and never land near the last place.
fn place(jump: u32) -> f64 {
    const STEP: f64 = 0.381_966;
    let back = (f64::from(jump) * STEP + STEP).fract();
    LAST_PLACE - (LAST_PLACE - FIRST_PLACE) * back
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(16);

    #[expect(
        clippy::unnecessary_wraps,
        reason = "the step takes a replay that may not be there"
    )]
    fn playing(at: f64) -> Option<Playing> {
        Some(Playing { at, length: 200.0 })
    }

    /// A game that plays a replay and loads for a while after each jump.
    struct Game {
        test: JumpTest,
        now: Instant,
        at: f64,
        loads_until: Instant,
        loads_for: Duration,
        news: Vec<News>,
        jumped_at: Vec<Instant>,
    }

    impl Game {
        fn new(loads_for: Duration) -> Game {
            let now = Instant::now();
            Game {
                test: JumpTest::new(),
                now,
                at: 5.0,
                loads_until: now,
                loads_for,
                news: Vec::new(),
                jumped_at: Vec::new(),
            }
        }

        fn frame(&mut self, held: bool) {
            self.now += FRAME;
            self.at += FRAME.as_secs_f64();
            let open = if self.now < self.loads_until {
                3_000
            } else {
                4
            };
            let (jump, news) = self.test.step(self.now, held, playing(self.at), Some(open));
            if let Some(to) = jump {
                self.at = to;
                self.loads_until = self.now + self.loads_for;
                self.jumped_at.push(self.now);
            }
            self.news.extend(news);
        }

        fn run(&mut self, time: Duration) {
            let end = self.now + time;
            while self.now < end {
                self.frame(false);
            }
        }
    }

    #[test]
    fn a_press_makes_every_jump_and_says_when_it_is_done() {
        let mut game = Game::new(Duration::from_secs(6));
        game.frame(true);
        assert_eq!(game.news, [News::Started { length: 200.0 }]);
        game.run(Duration::from_secs(400));
        assert_eq!(game.jumped_at.len(), 30);
        assert_eq!(game.news.len(), 32);
        assert_eq!(game.news.last(), Some(&News::Done { jumps: 30 }));
        for (index, news) in game.news[1..31].iter().enumerate() {
            let News::Jump { number, to, .. } = news else {
                panic!("{news:?} is no jump");
            };
            assert_eq!(usize::try_from(*number).unwrap(), index + 1);
            assert!((4.0..=140.0).contains(to), "{to}");
        }
    }

    #[test]
    fn every_third_jump_follows_at_once_and_the_others_wait_for_the_loads() {
        let mut game = Game::new(Duration::from_secs(6));
        game.frame(true);
        game.run(Duration::from_secs(400));
        assert_eq!(game.jumped_at.len(), 30);
        for (index, pair) in game.jumped_at.windows(2).enumerate() {
            let apart = pair[1] - pair[0];
            let number = index + 2;
            if number % 3 == 0 {
                assert!(apart >= Duration::from_millis(800), "{number} {apart:?}");
                assert!(apart < Duration::from_millis(850), "{number} {apart:?}");
            } else {
                assert!(apart >= Duration::from_secs(7), "{number} {apart:?}");
                assert!(apart < Duration::from_millis(7_100), "{number} {apart:?}");
            }
        }
    }

    #[test]
    fn a_jump_with_nothing_to_load_still_waits_two_seconds() {
        let mut game = Game::new(Duration::ZERO);
        game.frame(true);
        game.run(Duration::from_secs(20));
        let apart = game.jumped_at[1] - game.jumped_at[0];
        assert!(apart >= Duration::from_secs(2), "{apart:?}");
        assert!(apart < Duration::from_millis(2_100), "{apart:?}");
    }

    #[test]
    fn loads_that_never_end_hold_a_jump_back_for_45_s_at_most() {
        let mut game = Game::new(Duration::from_secs(1_000));
        game.at = 0.0;
        game.frame(true);
        game.run(Duration::from_secs(60));
        let apart = game.jumped_at[1] - game.jumped_at[0];
        assert!(apart >= Duration::from_secs(45), "{apart:?}");
        assert!(apart < Duration::from_millis(45_100), "{apart:?}");
    }

    #[test]
    fn a_jump_comes_before_the_replay_runs_out() {
        let start = Instant::now();
        let mut test = JumpTest::new();
        test.step(start, true, playing(10.0), Some(5_000));
        let soon = start + Duration::from_secs(3);
        assert_eq!(test.step(soon, false, playing(196.9), Some(5_000)).0, None);
        assert!(
            test.step(soon, false, playing(197.0), Some(5_000))
                .0
                .is_some()
        );
    }

    #[test]
    fn unknown_loads_are_given_15_s() {
        let start = Instant::now();
        let mut test = JumpTest::new();
        test.step(start, true, playing(10.0), None);
        let at = |millis| start + Duration::from_millis(millis);
        assert_eq!(test.step(at(14_999), false, playing(25.0), None).0, None);
        let (jump, news) = test.step(at(15_000), false, playing(25.0), None);
        let to = jump.unwrap();
        assert_eq!(
            news,
            Some(News::Jump {
                number: 1,
                to,
                waited: Duration::from_secs(15),
                open: None
            })
        );
    }

    #[test]
    fn loads_that_come_back_start_the_quiet_second_anew() {
        let start = Instant::now();
        let mut test = JumpTest::new();
        let at = |millis| start + Duration::from_millis(millis);
        test.step(start, true, playing(10.0), Some(900));
        for (millis, open) in [(5_000, 20), (5_900, 21), (6_000, 20), (6_999, 0)] {
            assert_eq!(
                test.step(at(millis), false, playing(12.0), Some(open)).0,
                None,
                "after {millis} ms"
            );
        }
        assert!(
            test.step(at(7_000), false, playing(12.0), Some(0))
                .0
                .is_some()
        );
    }

    #[test]
    fn a_press_with_no_replay_only_says_so() {
        let start = Instant::now();
        let mut test = JumpTest::new();
        assert_eq!(
            test.step(start, true, None, Some(0)),
            (None, Some(News::NoReplay))
        );
        assert_eq!(test.step(start, true, None, Some(0)), (None, None));
    }

    #[test]
    fn a_second_press_or_leaving_the_replay_stops_the_test() {
        for (held, now_playing) in [(true, playing(60.0)), (false, None)] {
            let mut game = Game::new(Duration::ZERO);
            game.frame(true);
            game.run(Duration::from_secs(3));
            assert_eq!(game.jumped_at.len(), 1);
            let later = game.now + FRAME;
            assert_eq!(
                game.test.step(later, held, now_playing, Some(0)),
                (None, Some(News::Stopped { jumps: 1 }))
            );
            assert_eq!(
                game.test
                    .step(later + LONGEST_WAIT, held, now_playing, Some(0)),
                (None, None)
            );
        }
    }

    /// Launches of two builds are only alike while the places never change,
    /// so the first ones are held to their numbers.
    #[test]
    fn the_first_places_stay_where_they_are() {
        for (jump, share) in [(0, 0.440_263), (1, 0.180_526), (2, 0.600_789)] {
            assert!((place(jump) - share).abs() < 1e-5, "jump {jump}");
        }
    }

    #[test]
    fn the_places_are_the_same_each_time_and_far_from_the_last() {
        let places: Vec<f64> = (0..JUMPS).map(place).collect();
        assert_eq!(places, (0..JUMPS).map(place).collect::<Vec<_>>());
        for pair in places.windows(2) {
            assert!((pair[1] - pair[0]).abs() >= 0.25, "{pair:?}");
        }
        for place in &places {
            assert!((0.02..=0.70).contains(place), "{place}");
        }
        let near = |spot: f64| places.iter().any(|place| (place - spot).abs() < 0.03);
        assert!(near(0.05) && near(0.2) && near(0.35) && near(0.5) && near(0.65));
    }
}
