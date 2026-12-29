//! One pass of a replay, twice from its start to its end without a jump. The
//! first time the speed is noted. The second time pictures are kept, ten a
//! second but for the start, to see what pops up in one frame. That costs
//! time and so stays out of the first. Two versions of the mod that play the
//! same replay this way go through the same. Another plan has a stretch of
//! the replay played for its pictures alone, once for each way to shade it.

use std::time::{Duration, Instant};

use crate::bench::loads::Wait;
use crate::hook::replays::{Playing, Wish};

/// Milliseconds of the replay between two pictures at its start, where the
/// drive sets off, and from this moment on, a whole number of the first.
const AT_THE_START: u32 = 2_000;
const BETWEEN_PICTURES: u32 = 100;
const START: u32 = 20_000;

/// The replay goes in steps of this many seconds a frame for this many
/// frames before each picture, so the picture shows the same moment in every
/// pass and what the game carries over from the frames before is alike too.
const STEP: f64 = 1.0 / 60.0;
const STEPS: u32 = 30;

/// How much of a step the replay may be off a step's place.
const OFF: f64 = 0.01;

/// The replay starts over once it is past its end, so a run stops this many
/// seconds before.
const BEFORE_THE_END: f64 = 0.5;

/// How far the replay may stand from where the pass set it before somebody
/// else moved it, in seconds.
const MOVED: f64 = 1.0;

/// What a run of a pass is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Speed,
    Pictures,
    /// Pictures with the game's own shading of corners.
    GameShade,
    /// Pictures with no corner shaded.
    NoShade,
}

impl Run {
    /// What the number of a picture has on top of the millisecond it shows,
    /// or nothing where a run keeps none. No replay is 1,000 s long.
    fn first_picture(self) -> Option<u32> {
        match self {
            Run::Speed => None,
            Run::Pictures => Some(0),
            Run::GameShade => Some(1_000_000),
            Run::NoShade => Some(2_000_000),
        }
    }
}

/// The runs of a pass and how much of the replay each of them plays.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// One after the other, each from the replay's start.
    runs: &'static [Run],
    /// From this millisecond of the replay on there are ten pictures a second.
    start: u32,
    /// The second of the replay a run ends at, where the replay is that long.
    end: f64,
}

/// The whole replay for its speed and once more for its pictures.
pub const WHOLE: Plan = Plan {
    runs: &[Run::Speed, Run::Pictures],
    start: START,
    end: f64::INFINITY,
};

/// The stretch of the short replay where poles stand before the white building
/// by the Ringwerk, driven at 160 to 180 km/h, once with each shading of the
/// corners and once with none.
pub const SHADES: Plan = Plan {
    runs: &[Run::Pictures, Run::GameShade, Run::NoShade],
    start: 38_000,
    end: 58.0,
};

impl Plan {
    /// The run behind this one.
    fn after(self, run: Run) -> Option<Run> {
        let mut runs = self.runs.iter().copied();
        runs.find(|&one| one == run)?;
        runs.next()
    }
}

/// What a frame has to say about the pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// The key was pressed with no replay playing.
    NoReplay,
    /// The pass starts in a replay this many seconds long.
    Started { length: f64 },
    /// The world is there, or was waited for as long as it gets, and a run
    /// sets off with this many loads open.
    SetOff {
        run: Run,
        waited: Duration,
        open: Option<u32>,
    },
    /// A run came to the replay's end.
    Played { run: Run },
    /// The key was pressed again, the replay was left or somebody moved it,
    /// at this second of the run.
    Stopped { run: Run, at: f64 },
}

/// What a frame of the pass asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answer {
    pub wish: Wish,
    /// The run the frame before this one belongs to, where it is to be noted.
    pub note: Option<Run>,
    /// The number of the picture to be kept of this frame, the millisecond of
    /// the replay it shows and what its run has on top.
    pub picture: Option<u32>,
    pub news: Option<News>,
}

impl Answer {
    const NOTHING: Answer = Answer {
        wish: Wish::Nothing,
        note: None,
        picture: None,
        news: None,
    };

    fn news(news: News) -> Answer {
        Answer {
            news: Some(news),
            ..Answer::NOTHING
        }
    }
}

/// The key and the pass under way.
#[derive(Debug)]
pub struct Pass {
    plan: Plan,
    held: bool,
    stage: Option<Stage>,
}

#[derive(Clone, Copy, Debug)]
enum Stage {
    /// The replay stands at its start while the world loads.
    Loading { run: Run, wait: Wait },
    /// The replay plays, set to this second by the frame before, with this
    /// picture next.
    Playing { run: Run, set_to: f64, next: u32 },
}

impl Pass {
    #[must_use]
    pub const fn of(plan: Plan) -> Pass {
        Pass {
            plan,
            held: false,
            stage: None,
        }
    }

    /// Whether no pass is under way.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.stage.is_none()
    }

    /// Looks at the key, the replay, the loads still open and the seconds
    /// this frame moves the game on by, once a frame.
    pub fn step(
        &mut self,
        now: Instant,
        held: bool,
        playing: Option<Playing>,
        open: Option<u32>,
        seconds: Option<f32>,
    ) -> Answer {
        let pressed = held && !self.held;
        self.held = held;
        let Some(stage) = &mut self.stage else {
            return match (pressed, playing) {
                (false, _) => Answer::NOTHING,
                (true, None) => Answer::news(News::NoReplay),
                (true, Some(Playing { length, .. })) => {
                    let first = self.plan.runs.first();
                    self.stage = first.map(|&run| Stage::loading(run, now));
                    Answer {
                        wish: Wish::JumpTo(0.0),
                        ..Answer::news(News::Started { length })
                    }
                }
            };
        };
        let Some(replay) = playing.filter(|_| !pressed) else {
            let stopped = stage.stopped();
            self.stage = None;
            // one that still plays was perhaps standing still
            let wish = playing.map_or(Wish::Nothing, |_| Wish::Pace(1.0));
            return Answer {
                wish,
                ..Answer::news(stopped)
            };
        };
        let (next, answer) = match *stage {
            Stage::Loading { run, wait } => load(run, wait, now, open, replay, seconds),
            Stage::Playing { run, set_to, next } => {
                play(self.plan, run, set_to, next, now, replay, seconds)
            }
        };
        self.stage = next;
        answer
    }
}

impl Stage {
    fn loading(run: Run, since: Instant) -> Stage {
        Stage::Loading {
            run,
            wait: Wait::since(since),
        }
    }

    fn stopped(self) -> News {
        match self {
            Stage::Loading { run, .. } => News::Stopped { run, at: 0.0 },
            Stage::Playing { run, set_to, .. } => News::Stopped { run, at: set_to },
        }
    }
}

/// A frame while the world loads around the replay's start.
fn load(
    run: Run,
    mut wait: Wait,
    now: Instant,
    open: Option<u32>,
    replay: Playing,
    seconds: Option<f32>,
) -> (Option<Stage>, Answer) {
    if !wait.is_over(now, open) {
        let answer = Answer {
            wish: Wish::Pace(0.0),
            ..Answer::NOTHING
        };
        return (Some(Stage::Loading { run, wait }), answer);
    }
    let waited = wait.so_far(now);
    let (wish, set_to, _) = go_on(replay.at, seconds, None);
    let answer = Answer {
        wish,
        ..Answer::news(News::SetOff { run, waited, open })
    };
    let stage = Stage::Playing {
        run,
        set_to,
        next: AT_THE_START,
    };
    (Some(stage), answer)
}

/// A frame while a run plays.
fn play(
    plan: Plan,
    run: Run,
    set_to: f64,
    next: u32,
    now: Instant,
    replay: Playing,
    seconds: Option<f32>,
) -> (Option<Stage>, Answer) {
    let end = plan.end.min(replay.length - BEFORE_THE_END);
    let is_moved = (replay.at - set_to).abs() > MOVED;
    // a long frame may have carried the replay over its end, where it starts over
    if set_to >= end {
        let (stage, wish) = match plan.after(run) {
            Some(next) => (Some(Stage::loading(next, now)), Wish::JumpTo(0.0)),
            None => (None, Wish::Pace(0.0)),
        };
        let answer = Answer {
            wish,
            note: (!is_moved).then_some(run),
            ..Answer::news(News::Played { run })
        };
        return (stage, answer);
    }
    if is_moved {
        return (None, Answer::news(News::Stopped { run, at: set_to }));
    }
    let moment = f64::from(next) / 1000.0;
    let first = run.first_picture().filter(|_| moment <= end);
    let (wish, set_to, shows_it) = go_on(replay.at, seconds, first.map(|_| moment));
    let answer = Answer {
        wish,
        note: Some(run),
        picture: first
            .filter(|_| shows_it)
            .map(|first| first.saturating_add(next)),
        news: None,
    };
    let next = if shows_it {
        after(next, plan.start)
    } else {
        next
    };
    (Some(Stage::Playing { run, set_to, next }), answer)
}

/// The millisecond of the picture that comes after this one, where there are
/// ten a second from `start` on.
fn after(picture: u32, start: u32) -> u32 {
    picture.saturating_add(if picture < start {
        AT_THE_START
    } else {
        BETWEEN_PICTURES
    })
}

/// What a frame of so many seconds asks for as it goes on from `at`, the
/// moment that brings the replay to, and whether that is the one of the
/// picture that comes next. Before a picture the frame counts as long as its
/// step and not as long as it took, for the replay, the camera and the world
/// alike, so a camera that swings behind the car swings the same in every
/// pass. Any other frame keeps its own length.
fn go_on(at: f64, seconds: Option<f32>, picture: Option<f64>) -> (Wish, f64, bool) {
    let own = Wish::Pace(1.0);
    let Some(seconds) = seconds.filter(|&seconds| seconds > 0.0) else {
        return (own, at, false);
    };
    let free = at + f64::from(seconds);
    let Some(picture) = picture.filter(|picture| free >= picture - f64::from(STEPS) * STEP) else {
        return (own, free, false);
    };
    let left = ((picture - at) / STEP - OFF).ceil() - 1.0;
    let left = left.clamp(0.0, f64::from(STEPS));
    let to = picture - left * STEP;
    (Wish::LastFor(length(to - at)), to, left <= 0.0)
}

/// The length of a frame as the game holds it.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the game holds it as 32 bits, which is exact to a millionth of a step"
)]
fn length(seconds: f64) -> f32 {
    seconds as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::loads::LONGEST_WAIT;

    /// A game that plays a replay of ten seconds at the pace it is told.
    struct Game {
        pass: Pass,
        now: Instant,
        /// How long each frame takes, and one frame that takes longer.
        frame: Duration,
        hitch: Option<(f64, Duration)>,
        at: f64,
        pace: f32,
        length: f64,
        loads_until: Instant,
        loads_for: Duration,
        /// How many loads are open while the world loads, and whether the
        /// game can say.
        blind: bool,
        news: Vec<News>,
        /// What each noted frame showed, and each kept picture.
        noted: Vec<(Run, f64)>,
        pictures: Vec<(u32, f64)>,
        jumps: Vec<f32>,
        /// The moment every frame showed.
        shown: Vec<f64>,
        /// Where a camera stands that swings behind the car, and where it
        /// stood in each picture.
        swing: f64,
        swung: Vec<f64>,
    }

    impl Game {
        fn new(frame: Duration) -> Game {
            let now = Instant::now();
            Game {
                pass: Pass::of(WHOLE),
                now,
                frame,
                hitch: None,
                at: 4.0,
                pace: 1.0,
                length: 10.0,
                loads_until: now,
                loads_for: Duration::from_secs(3),
                blind: false,
                news: Vec::new(),
                noted: Vec::new(),
                pictures: Vec::new(),
                jumps: Vec::new(),
                shown: Vec::new(),
                swing: 0.0,
                swung: Vec::new(),
            }
        }

        fn frame(&mut self, held: bool) {
            let mut length = self.frame;
            if let Some((at, hitch)) = self.hitch
                && self.pace > 0.0
                && self.at >= at
            {
                length = hitch;
                self.hitch = None;
            }
            self.now += length;
            let open = match (self.blind, self.now < self.loads_until) {
                (true, _) => None,
                (false, true) => Some(3_000),
                (false, false) => Some(4),
            };
            let before = self.at;
            let playing = Playing {
                at: self.at,
                length: self.length,
            };
            let mut seconds = length.as_secs_f32();
            let answer = self
                .pass
                .step(self.now, held, Some(playing), open, Some(seconds));
            match answer.wish {
                Wish::JumpTo(to) => {
                    self.at = f64::from(to);
                    self.jumps.push(to);
                    self.loads_until = self.now + self.loads_for;
                }
                Wish::Pace(pace) => self.pace = pace,
                Wish::LastFor(wanted) => seconds = wanted,
                Wish::Nothing => {}
                Wish::Save | Wish::TakeBack => panic!("a pass saves nothing"),
            }
            // the game's own sum, a 32 bit product added to a 64 bit moment
            self.at += f64::from(seconds * self.pace);
            if self.at > self.length {
                self.at = 0.0;
            }
            // a car in a bend at 20 m/s, and a camera a fifth of a second behind it by the frame's time
            let car = 10.0 * (2.0 * self.at).sin();
            self.swing += (car - self.swing) * (1.0 - (-f64::from(seconds) / 0.2).exp());
            self.swung.extend(answer.picture.map(|_| self.swing));
            self.shown.push(self.at);
            self.noted.extend(answer.note.map(|run| (run, before)));
            self.pictures
                .extend(answer.picture.map(|number| (number, self.at)));
            self.news.extend(answer.news);
        }

        /// Plays until the news say so.
        fn until(&mut self, done: impl Fn(&News) -> bool) {
            self.while_it(|game| !game.news.iter().any(&done));
        }

        /// Plays while the game is so, or for five minutes at most.
        fn while_it(&mut self, is_so: impl Fn(&Game) -> bool) {
            let end = self.now + Duration::from_secs(300);
            while is_so(self) {
                assert!(self.now < end, "never came, {:?}", self.news);
                self.frame(false);
            }
        }

        /// Plays a pass of this plan and answers the runs that came to their
        /// end.
        fn runs_of(&mut self, plan: Plan) -> Vec<Run> {
            self.pass = Pass::of(plan);
            self.frame(true);
            self.while_it(|game| !game.pass.is_over());
            let mut runs = Vec::new();
            for news in &self.news {
                if let News::Played { run } = news {
                    runs.push(*run);
                }
            }
            runs
        }

        fn whole_pass(&mut self) {
            self.frame(true);
            self.until(|news| {
                matches!(
                    news,
                    News::Played { run: Run::Pictures } | News::Stopped { .. }
                )
            });
        }
    }

    fn at_fps(fps: f64) -> Game {
        Game::new(Duration::from_secs_f64(1.0 / fps))
    }

    #[test]
    fn a_pass_plays_the_replay_twice_from_its_start_to_its_end() {
        let mut game = at_fps(75.0);
        game.whole_pass();
        assert_eq!(game.jumps, [0.0, 0.0]);
        let [
            News::Started { length },
            News::SetOff {
                run: Run::Speed,
                open: Some(4),
                ..
            },
            News::Played { run: Run::Speed },
            News::SetOff {
                run: Run::Pictures,
                open: Some(4),
                ..
            },
            News::Played { run: Run::Pictures },
        ] = game.news[..]
        else {
            panic!("{:?}", game.news);
        };
        assert!((length - 10.0).abs() < 1e-9);
        // the replay stands still afterwards
        assert!(game.pace <= 0.0);
        let at = game.at;
        game.frame(false);
        assert!((game.at - at).abs() < 1e-9);
    }

    #[test]
    fn every_frame_of_the_speed_run_is_noted_at_the_replay_s_own_pace() {
        let mut game = at_fps(75.0);
        game.whole_pass();
        let speed: Vec<f64> = game
            .noted
            .iter()
            .filter(|(run, _)| *run == Run::Speed)
            .map(|&(_, at)| at)
            .collect();
        assert!(speed[0] < 0.1, "starts at {}", speed[0]);
        assert!(speed.last().unwrap() > &9.4);
        for pair in speed.windows(2) {
            let step = pair[1] - pair[0];
            assert!((step - 1.0 / 75.0).abs() < 1e-6, "{pair:?}");
        }
    }

    #[test]
    fn the_last_frame_of_a_run_is_noted_and_the_start_of_the_next_is_not() {
        let mut game = at_fps(75.0);
        game.hitch = Some((9.4, Duration::from_secs(2)));
        game.whole_pass();
        let last = |run: Run| {
            let mut of_run = game.noted.iter().filter(|(noted, _)| *noted == run);
            of_run.next_back().unwrap().1
        };
        // the long frame of the first run carried the replay over its end, where it starts over
        assert!((9.38..9.42).contains(&last(Run::Speed)));
        assert!(last(Run::Pictures) >= 9.5);
        for pair in game.noted.windows(2) {
            assert!(pair[1].1 > pair[0].1 || pair[1].0 != pair[0].0, "{pair:?}");
        }
    }

    #[test]
    fn between_the_pictures_the_replay_goes_at_its_own_pace() {
        let mut game = at_fps(75.0);
        game.whole_pass();
        let moments: Vec<f64> = game
            .noted
            .iter()
            .filter(|(run, _)| *run == Run::Pictures)
            .map(|&(_, at)| at)
            .collect();
        let own = moments
            .windows(2)
            .filter(|pair| pair[1] % 2.0 > 0.1 && pair[1] % 2.0 < 1.4);
        assert!(own.clone().count() > 300);
        for pair in own {
            let step = pair[1] - pair[0];
            assert!((step - 1.0 / 75.0).abs() < 1e-6, "{pair:?}");
        }
    }

    /// A pass whose replay was started at `start`, asked frame by frame.
    fn started(start: Instant) -> Pass {
        let mut pass = Pass::of(WHOLE);
        let answer = pass.step(start, true, Some(replay(4.0)), Some(3_000), Some(0.016));
        assert_eq!(answer.wish, Wish::JumpTo(0.0));
        pass
    }

    fn replay(at: f64) -> Playing {
        Playing { at, length: 10.0 }
    }

    #[test]
    fn a_minute_to_the_moment_is_all_the_world_gets() {
        let start = Instant::now();
        let mut pass = started(start);
        for (millis, wish, sets_off) in [
            (59_999, Wish::Pace(0.0), false),
            (60_000, Wish::Pace(1.0), true),
        ] {
            let now = start + Duration::from_millis(millis);
            let answer = pass.step(now, false, Some(replay(0.0)), Some(3_000), Some(0.016));
            assert_eq!(answer.wish, wish, "after {millis} ms");
            assert_eq!(answer.news.is_some(), sets_off, "after {millis} ms");
        }
    }

    #[test]
    fn a_replay_is_moved_once_it_stands_more_than_a_second_off() {
        for (at, stopped) in [(1.0, false), (1.001, true)] {
            let start = Instant::now();
            let mut pass = started(start);
            let later = start + LONGEST_WAIT;
            // a frame with no length, so the replay is left at the very start
            pass.step(later, false, Some(replay(0.0)), Some(0), Some(0.0));
            let answer = pass.step(later, false, Some(replay(at)), Some(0), Some(0.016));
            let news = Some(News::Stopped {
                run: Run::Speed,
                at: 0.0,
            });
            assert_eq!(answer.news == news, stopped, "at {at}");
        }
    }

    #[test]
    fn a_frame_with_no_length_just_before_a_picture_leaves_it_to_the_next() {
        let mut game = at_fps(60.0);
        game.frame(true);
        game.until(|news| matches!(news, News::Played { run: Run::Speed }));
        game.while_it(|game| game.at < 1.9 || game.at > 2.0);
        let playing = replay(game.at);
        let answer = game
            .pass
            .step(game.now, false, Some(playing), Some(4), Some(0.0));
        assert_eq!(answer.wish, Wish::Pace(1.0));
        assert_eq!(answer.picture, None);
        game.while_it(|game| game.pictures.is_empty());
        assert!((game.pictures[0].1 - 2.0).abs() < 1e-5);
    }

    #[test]
    fn the_replay_stands_at_its_start_until_the_world_is_there() {
        let mut game = at_fps(60.0);
        game.loads_for = Duration::from_secs(20);
        game.frame(true);
        game.until(|news| matches!(news, News::SetOff { .. }));
        let Some(News::SetOff { waited, .. }) = game.news.last() else {
            panic!("{:?}", game.news);
        };
        // the loads and a second without
        assert!(waited.as_secs_f64() > 20.9 && waited.as_secs_f64() < 21.2);
        assert!(game.at < 0.1, "at {}", game.at);
        assert_eq!(game.noted, []);
    }

    #[test]
    fn a_world_that_never_finishes_loading_is_left_behind_after_a_minute() {
        let mut game = at_fps(60.0);
        game.loads_for = Duration::from_secs(1_000);
        game.frame(true);
        game.until(|news| matches!(news, News::SetOff { .. }));
        let Some(News::SetOff { waited, open, .. }) = game.news.last() else {
            panic!("{:?}", game.news);
        };
        assert!(waited.as_secs_f64() >= 60.0 && waited.as_secs_f64() < 60.1);
        assert_eq!(*open, Some(3_000));
    }

    #[test]
    fn where_nobody_counts_the_loads_the_world_gets_a_quarter_of_a_minute() {
        let mut game = at_fps(60.0);
        game.blind = true;
        game.frame(true);
        game.until(|news| matches!(news, News::SetOff { .. }));
        let Some(News::SetOff { waited, open, .. }) = game.news.last() else {
            panic!("{:?}", game.news);
        };
        assert!(waited.as_secs_f64() >= 15.0 && waited.as_secs_f64() < 15.1);
        assert_eq!(*open, None);
    }

    #[test]
    fn the_pictures_show_the_same_moments_at_any_frame_rate() {
        for fps in [23.0, 47.3, 60.0, 71.4, 144.0, 333.0] {
            let mut game = at_fps(fps);
            game.whole_pass();
            let numbers: Vec<u32> = game.pictures.iter().map(|&(number, _)| number).collect();
            assert_eq!(numbers, [2_000, 4_000, 6_000, 8_000], "at {fps} a second");
            for &(number, at) in &game.pictures {
                let wanted = f64::from(number) / 1000.0;
                assert!((at - wanted).abs() < 1e-5, "{at} at {fps} a second");
            }
        }
    }

    #[test]
    fn a_stretch_is_played_for_the_same_pictures_in_each_shade() {
        for (length, last) in [(165.0, 58_000), (40.0, 39_500)] {
            let mut game = at_fps(75.0);
            game.length = length;
            assert_eq!(game.runs_of(SHADES), SHADES.runs, "{length} s long");
            assert!(game.pass.is_over());
            let sparse = (2_000..38_000).step_by(2_000);
            let moments: Vec<u32> = sparse.chain((38_000..=last).step_by(100)).collect();
            let wanted: Vec<u32> = [0, 1_000_000, 2_000_000]
                .into_iter()
                .flat_map(|first| moments.iter().map(move |moment| first + moment))
                .collect();
            let numbers: Vec<u32> = game.pictures.iter().map(|&(number, _)| number).collect();
            assert_eq!(numbers, wanted, "{length} s long");
            assert_eq!(game.jumps, [0.0; 3]);
            // no run goes on behind its end
            let end = f64::from(last) / 1000.0;
            assert!(game.noted.iter().all(|&(_, at)| at < end + 0.1));
        }
    }

    #[test]
    fn a_long_replay_has_ten_pictures_a_second_after_its_first_twenty() {
        for fps in [38.0, 60.0, 143.0] {
            let mut game = at_fps(fps);
            game.length = 46.0;
            game.whole_pass();
            let numbers: Vec<u32> = game.pictures.iter().map(|&(number, _)| number).collect();
            let mut expected: Vec<u32> = (1..10).map(|each| each * 2_000).collect();
            expected.extend((200..=455).map(|each| each * 100));
            assert_eq!(numbers, expected, "at {fps} a second");
            for &(number, at) in &game.pictures {
                let wanted = f64::from(number) / 1000.0;
                assert!((at - wanted).abs() < 1e-5, "{at} at {fps} a second");
            }
        }
    }

    #[test]
    fn the_frames_before_a_picture_show_the_same_moments_too() {
        for fps in [31.0, 60.0, 90.0, 143.0] {
            let mut game = at_fps(fps);
            game.whole_pass();
            let picture = game.pictures[1].1;
            let shown = game
                .shown
                .iter()
                .rposition(|&at| (at - picture).abs() < 1e-9)
                .unwrap();
            for back in 0..=30_u32 {
                let at = game.shown[shown - back as usize];
                let wanted = 4.0 - f64::from(back) / 60.0;
                assert!((at - wanted).abs() < 1e-5, "{back} back at {fps} a second");
            }
        }
    }

    #[test]
    fn a_camera_that_swings_behind_the_car_stands_alike_in_every_picture() {
        let mut slow = at_fps(60.0);
        slow.whole_pass();
        assert_eq!(slow.swung.len(), 4);
        for fps in [66.0, 72.4, 80.0] {
            let mut game = at_fps(fps);
            game.whole_pass();
            for (one, other) in slow.swung.iter().zip(&game.swung) {
                assert!((one - other).abs() < 0.005, "{one} {other} at {fps}");
            }
        }
    }

    #[test]
    fn a_long_frame_loses_no_picture() {
        // over the start of the last half second, within it and over the picture
        for at in [3.2, 3.45, 3.7, 3.99] {
            let mut game = at_fps(60.0);
            game.whole_pass();
            let mut late = at_fps(60.0);
            late.frame(true);
            late.until(|news| matches!(news, News::Played { run: Run::Speed }));
            late.hitch = Some((at, Duration::from_millis(900)));
            late.until(|news| matches!(news, News::Played { run: Run::Pictures }));
            assert_eq!(late.hitch, None);
            let numbers = |game: &Game| -> Vec<u32> {
                game.pictures.iter().map(|&(number, _)| number).collect()
            };
            assert_eq!(numbers(&late), numbers(&game), "a long frame at {at}");
            let (_, shown) = late.pictures[1];
            assert!((shown - 4.0).abs() < 1e-5, "{shown}");
        }
    }

    #[test]
    fn a_long_frame_at_the_end_still_ends_the_run() {
        let mut game = at_fps(60.0);
        game.hitch = Some((9.4, Duration::from_secs(2)));
        game.whole_pass();
        assert_eq!(game.hitch, None);
        assert!(
            game.news.contains(&News::Played { run: Run::Speed }),
            "{:?}",
            game.news
        );
        assert!(
            !game
                .news
                .iter()
                .any(|news| matches!(news, News::Stopped { .. }))
        );
    }

    #[test]
    fn the_key_without_a_replay_starts_nothing() {
        let mut pass = Pass::of(WHOLE);
        let now = Instant::now();
        let answer = pass.step(now, true, None, Some(0), Some(0.016));
        assert_eq!(answer, Answer::news(News::NoReplay));
        // held on, and let go
        for held in [true, false] {
            let answer = pass.step(now, held, None, Some(0), Some(0.016));
            assert_eq!(answer, Answer::NOTHING);
        }
    }

    #[test]
    fn without_the_key_nothing_is_asked_of_the_game() {
        let mut game = at_fps(60.0);
        for _ in 0..200 {
            game.frame(false);
        }
        assert_eq!(game.news, []);
        assert_eq!(game.noted, []);
        assert_eq!(game.jumps, []);
    }

    #[test]
    fn the_key_stops_a_pass_and_the_replay_goes_on() {
        let mut game = at_fps(60.0);
        game.frame(true);
        game.until(|news| matches!(news, News::SetOff { .. }));
        for _ in 0..120 {
            game.frame(false);
        }
        game.frame(true);
        let Some(News::Stopped {
            run: Run::Speed,
            at,
        }) = game.news.last()
        else {
            panic!("{:?}", game.news);
        };
        assert!((at - 2.0).abs() < 0.1, "at {at}");
        assert!((game.pace - 1.0).abs() < 1e-6);
        let noted = game.noted.len();
        for _ in 0..60 {
            game.frame(false);
        }
        assert_eq!(game.noted.len(), noted);
    }

    #[test]
    fn the_key_stops_a_pass_that_still_loads() {
        let mut game = at_fps(60.0);
        game.loads_for = Duration::from_secs(20);
        game.frame(true);
        for _ in 0..60 {
            game.frame(false);
        }
        game.frame(true);
        assert!(matches!(
            game.news.last(),
            Some(News::Stopped {
                run: Run::Speed,
                ..
            })
        ));
        assert!((game.pace - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_replay_that_is_left_or_moved_ends_the_pass() {
        let mut game = at_fps(60.0);
        game.frame(true);
        game.until(|news| matches!(news, News::SetOff { .. }));
        for _ in 0..60 {
            game.frame(false);
        }
        let mut moved = game;
        moved.at = 7.0;
        moved.frame(false);
        let Some(News::Stopped {
            run: Run::Speed,
            at,
        }) = moved.news.last()
        else {
            panic!("{:?}", moved.news);
        };
        assert!((at - 1.0).abs() < 0.1, "at {at}");

        let mut left = at_fps(60.0);
        left.frame(true);
        left.until(|news| matches!(news, News::SetOff { .. }));
        let answer = left.pass.step(left.now, false, None, Some(4), Some(0.016));
        assert!(matches!(answer.news, Some(News::Stopped { .. })));
        assert_eq!(answer.wish, Wish::Nothing);
    }

    #[test]
    fn a_frame_whose_length_nobody_knows_plays_on_and_keeps_no_picture() {
        let mut game = at_fps(60.0);
        game.frame(true);
        game.until(|news| {
            matches!(
                news,
                News::SetOff {
                    run: Run::Pictures,
                    ..
                }
            )
        });
        for seconds in [None, Some(0.0)] {
            let playing = Playing {
                at: game.at,
                length: 10.0,
            };
            let answer = game
                .pass
                .step(game.now, false, Some(playing), Some(4), seconds);
            assert_eq!(answer.wish, Wish::Pace(1.0));
            assert_eq!(answer.picture, None);
        }
    }
}
