//! Holds the picture with the fix under test against the one without it. It
//! was made for the check of single triangles (BUILD-044), so the fix is
//! called the check here. A replay plays, and every two seconds it stands
//! still. Then the same moment is kept four times, with the check, without
//! it and both again, so what differs between with and without can be held
//! against what differs between two of a kind. After the last moment the
//! replay plays once more from its start with the check taking turns, for
//! the speed.

use std::time::Instant;

use acevo_hook::replays::{Playing, Wish};

use crate::loads::Wait;
use crate::pass::Run;
use crate::turns::{self, Turns};

/// Seconds of the replay between two moments.
const BETWEEN: u32 = 2;

/// How many frames each of the four pictures gets, so the smoothing over
/// time has forgotten the one before.
const SETTLE: u32 = 24;

/// How long such a frame counts, for the wind and all else that goes on
/// while the replay stands. Nought would divide by nothing in places nobody
/// has read.
const STILL: f32 = 0.0001;

/// How many frames of their own length come before them. The camera swings
/// behind the car and goes on for a while once the car stands, and in the
/// first replay it drifted through all four pictures.
const COME_TO_REST: u32 = 90;

/// The pictures of a moment, and whether each has the check.
const PICTURES: [bool; 4] = [true, false, true, false];

/// The replay starts over once it is past its end, so it stops this many
/// seconds before.
const BEFORE_THE_END: f64 = 0.5;

/// How far the replay may go in a frame before somebody else moved it.
const MOVED: f64 = 1.0;

/// What a frame has to say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// The key was pressed with no replay playing.
    NoReplay,
    Started {
        moments: u32,
    },
    /// All pictures are kept, and the replay plays for the speed next.
    Kept,
    /// Both are done, and the check is on for good.
    Done,
    /// The key was pressed again, the replay was left or somebody moved it.
    Stopped,
}

/// What a frame asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answer {
    pub wish: Wish,
    /// Whether the check is to be on from this frame on, where that is said.
    pub check: Option<bool>,
    /// The same, for a turn that goes into the log.
    pub turn: Option<turns::News>,
    /// The run the frame before this one belongs to, where it is to be noted.
    pub note: Option<Run>,
    /// The number of the picture to keep of this frame, the moment in seconds
    /// and which of the four, from 1 on, as its last digit.
    pub picture: Option<u32>,
    pub news: Option<News>,
}

impl Answer {
    const NOTHING: Answer = Answer {
        wish: Wish::Nothing,
        check: None,
        turn: None,
        note: None,
        picture: None,
        news: None,
    };
}

#[derive(Debug)]
enum Stage {
    /// The replay stands at its start while the world loads.
    Loading { run: Run, wait: Wait },
    /// It plays until this second.
    Until { moment: u32, last: f64 },
    /// It stands there, for so many frames by now.
    Standing { moment: u32, frame: u32 },
    /// It plays for the speed.
    Turning { turns: Turns, last: f64 },
}

/// The key and what is under way.
#[derive(Debug, Default)]
pub struct Pairs {
    held: bool,
    stage: Option<Stage>,
}

/// The last moment of a replay this long.
fn last_moment(length: f64) -> u32 {
    let moments = (1..).map(|number: u32| number * BETWEEN);
    let there = moments.take_while(|&moment| f64::from(moment) <= length - BEFORE_THE_END);
    there.last().unwrap_or_default()
}

impl Pairs {
    #[must_use]
    pub const fn new() -> Pairs {
        Pairs {
            held: false,
            stage: None,
        }
    }

    /// Looks at the key, the replay and the loads still open, once a frame.
    pub fn step(
        &mut self,
        now: Instant,
        held: bool,
        playing: Option<Playing>,
        open: Option<u32>,
    ) -> Answer {
        let pressed = held && !self.held;
        self.held = held;
        let Some(stage) = self.stage.take() else {
            return self.start(now, pressed, playing);
        };
        let Some(replay) = playing.filter(|_| !pressed) else {
            return stopped(playing);
        };
        let (next, answer) = match stage {
            Stage::Loading { run, wait } => load(run, wait, now, open),
            Stage::Until { moment, last } => play(moment, last, now, replay),
            Stage::Standing { moment, frame } => stand(moment, frame),
            Stage::Turning { turns, last } => turn(turns, last, now, replay),
        };
        self.stage = next;
        answer
    }

    fn start(&mut self, now: Instant, pressed: bool, playing: Option<Playing>) -> Answer {
        if !pressed {
            return Answer::NOTHING;
        }
        let Some(replay) = playing else {
            return Answer {
                news: Some(News::NoReplay),
                ..Answer::NOTHING
            };
        };
        self.stage = Some(Stage::loading(Run::Pictures, now));
        Answer {
            wish: Wish::JumpTo(0.0),
            check: Some(true),
            news: Some(News::Started {
                moments: last_moment(replay.length) / BETWEEN,
            }),
            ..Answer::NOTHING
        }
    }
}

impl Stage {
    fn loading(run: Run, since: Instant) -> Stage {
        Stage::Loading {
            run,
            wait: Wait::since(since),
        }
    }
}

/// Whether somebody moved the replay since it stood at `last`.
fn is_moved(replay: Playing, last: f64) -> bool {
    (replay.at - last).abs() > MOVED
}

/// Leaves the replay playing, if there is one, and the check on.
fn stopped(playing: Option<Playing>) -> Answer {
    Answer {
        wish: playing.map_or(Wish::Nothing, |_| Wish::Pace(1.0)),
        check: Some(true),
        news: Some(News::Stopped),
        ..Answer::NOTHING
    }
}

fn load(run: Run, mut wait: Wait, now: Instant, open: Option<u32>) -> (Option<Stage>, Answer) {
    if !wait.is_over(now, open) {
        let answer = Answer {
            wish: Wish::Pace(0.0),
            ..Answer::NOTHING
        };
        return (Some(Stage::Loading { run, wait }), answer);
    }
    let (stage, turn) = match run {
        Run::Pictures => {
            let moment = BETWEEN;
            (Stage::Until { moment, last: 0.0 }, None)
        }
        Run::Speed => {
            // the turns start as if their own key had been pressed
            let mut turns = Turns::new();
            let turn = turns.step(now, true);
            (Stage::Turning { turns, last: 0.0 }, turn)
        }
    };
    // the stage has the replay go on from the next frame
    let answer = Answer {
        turn,
        ..Answer::NOTHING
    };
    (Some(stage), answer)
}

fn play(moment: u32, last: f64, now: Instant, replay: Playing) -> (Option<Stage>, Answer) {
    if is_moved(replay, last) {
        return (None, stopped(Some(replay)));
    }
    if moment > last_moment(replay.length) {
        let answer = Answer {
            wish: Wish::JumpTo(0.0),
            news: Some(News::Kept),
            ..Answer::NOTHING
        };
        return (Some(Stage::loading(Run::Speed, now)), answer);
    }
    let is_there = replay.at >= f64::from(moment);
    let (stage, pace) = if is_there {
        (Stage::Standing { moment, frame: 0 }, 0.0)
    } else {
        let last = replay.at;
        (Stage::Until { moment, last }, 1.0)
    };
    let answer = Answer {
        wish: Wish::Pace(pace),
        note: Some(Run::Pictures),
        ..Answer::NOTHING
    };
    (Some(stage), answer)
}

fn stand(moment: u32, frame: u32) -> (Option<Stage>, Answer) {
    let Some(still) = frame.checked_sub(COME_TO_REST) else {
        let frame = frame + 1;
        let next = Stage::Standing { moment, frame };
        return (Some(next), Answer::NOTHING);
    };
    let (number, of_it) = (still / SETTLE, still % SETTLE);
    let Some(&check) = PICTURES.get(number as usize) else {
        let last = f64::from(moment);
        let moment = moment + BETWEEN;
        let answer = Answer {
            check: Some(true),
            ..Answer::NOTHING
        };
        return (Some(Stage::Until { moment, last }), answer);
    };
    let answer = Answer {
        wish: Wish::LastFor(STILL),
        check: Some(check),
        picture: (of_it + 1 == SETTLE).then_some(moment * 10 + number + 1),
        ..Answer::NOTHING
    };
    let frame = frame + 1;
    (Some(Stage::Standing { moment, frame }), answer)
}

fn turn(mut turns: Turns, last: f64, now: Instant, replay: Playing) -> (Option<Stage>, Answer) {
    if is_moved(replay, last) {
        return (None, stopped(Some(replay)));
    }
    let is_over = replay.at >= replay.length - BEFORE_THE_END;
    let news = is_over.then_some(News::Done);
    let mut turn = turns.step(now, false);
    if is_over {
        // another press ends them with the check on
        turn = turns.step(now, true);
    }
    let answer = Answer {
        wish: Wish::Pace(if is_over { 0.0 } else { 1.0 }),
        turn,
        note: Some(Run::Speed),
        news,
        ..Answer::NOTHING
    };
    let last = replay.at;
    let next = (!is_over).then_some(Stage::Turning { turns, last });
    (next, answer)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// A game that plays a replay as it is told, 60 frames a second.
    struct Game {
        pairs: Pairs,
        now: Instant,
        at: f64,
        pace: f64,
        length: f64,
        check: bool,
        /// The loads the game has open.
        open: u32,
        /// Each picture with whether the check was on and the moment it shows.
        pictures: Vec<(u32, bool, f64)>,
        /// How long the wind blew by now, and by each picture.
        blew: f64,
        winds: Vec<f64>,
        news: Vec<News>,
        turns: Vec<(turns::News, f64)>,
        notes: [u32; 2],
    }

    impl Game {
        fn new(length: f64) -> Game {
            Game {
                pairs: Pairs::new(),
                now: Instant::now(),
                at: 1.0,
                pace: 1.0,
                length,
                check: true,
                open: 0,
                pictures: Vec::new(),
                blew: 0.0,
                winds: Vec::new(),
                news: Vec::new(),
                turns: Vec::new(),
                notes: [0; 2],
            }
        }

        fn frame(&mut self, held: bool, plays: bool) {
            let playing = plays.then_some(Playing {
                at: self.at,
                length: self.length,
            });
            let answer = self.pairs.step(self.now, held, playing, Some(self.open));
            let mut took = 1.0 / 60.0;
            match answer.wish {
                Wish::Pace(pace) => self.pace = f64::from(pace),
                Wish::JumpTo(to) => self.at = f64::from(to),
                Wish::LastFor(seconds) => took = f64::from(seconds),
                Wish::Nothing => {}
                Wish::Save | Wish::TakeBack => panic!("nothing is saved here"),
            }
            self.check = answer.check.unwrap_or(self.check);
            self.at += took * self.pace;
            self.blew += took;
            // past its end a replay starts over
            if self.at >= self.length {
                self.at -= self.length;
            }
            self.now += Duration::from_secs_f64(1.0 / 60.0);
            if let Some(number) = answer.picture {
                self.pictures.push((number, self.check, self.at));
                self.winds.push(self.blew);
            }
            self.news.extend(answer.news);
            self.turns.extend(answer.turn.map(|turn| (turn, self.at)));
            match answer.note {
                Some(Run::Pictures) => self.notes[0] += 1,
                Some(Run::Speed) => self.notes[1] += 1,
                None => {}
            }
        }

        /// Plays until nothing is under way any more.
        fn play(&mut self) {
            self.frame(true, true);
            for _ in 0..100_000 {
                if self.pairs.stage.is_none() {
                    return;
                }
                self.frame(false, true);
            }
            panic!("it never ends");
        }
    }

    #[test]
    fn each_moment_is_kept_twice_with_the_check_and_twice_without() {
        let mut game = Game::new(9.0);
        game.play();
        let started = News::Started { moments: 4 };
        assert_eq!(game.news, [started, News::Kept, News::Done]);
        let numbers: Vec<_> = game.pictures.iter().map(|&(number, ..)| number).collect();
        let expected: Vec<u32> = [2, 4, 6, 8]
            .into_iter()
            .flat_map(|moment| (1..=4).map(move |own| moment * 10 + own))
            .collect();
        assert_eq!(numbers, expected);
        for own in game.pictures.chunks(4) {
            let checks = own.iter().map(|&(_, check, _)| check);
            assert!(checks.eq([true, false, true, false]));
            // all four show the same moment, a frame past the asked one at most
            let (number, _, first) = own[0];
            let moment = f64::from(number / 10);
            assert!((moment..moment + 0.02).contains(&first), "{first}");
            assert!(own.iter().all(|&(.., at)| at.total_cmp(&first).is_eq()));
        }
        // a hundredth of a second of wind goes by from the first to the last of a moment
        let winds = game.winds.chunks(4).map(|own| own[3] - own[0]);
        assert!(winds.clone().all(|blew| blew < 0.01), "{winds:?}");
        // and the camera gets a second and a half of it to come to rest before them
        assert!(game.winds[4] - game.winds[3] > 3.4);
        assert!(game.check);
        assert!(game.pace.abs() < 0.1, "it stands at its end");
        assert!(
            game.notes[0] > 480 && game.notes[1] > 480,
            "{:?}",
            game.notes
        );
    }

    #[test]
    fn then_the_check_takes_turns_through_the_whole_replay() {
        let mut game = Game::new(13.0);
        game.play();
        let turns: Vec<_> = game.turns.iter().map(|&(turn, _)| turn).collect();
        let expected = [
            turns::News::Started,
            turns::News::Turn { on: true },
            turns::News::Turn { on: false },
            turns::News::Turn { on: true },
            turns::News::Stopped,
        ];
        assert_eq!(turns, expected);
        let at: Vec<_> = game.turns.iter().map(|&(_, at)| at.round()).collect();
        assert!(
            at.iter()
                .zip([0.0, 4.0, 8.0, 12.0, 13.0])
                .all(|(own, to)| (own - to).abs() < 1.1)
        );
    }

    #[test]
    fn nothing_starts_without_a_replay_or_a_press() {
        let mut game = Game::new(9.0);
        game.frame(false, true);
        assert_eq!(game.news, []);
        game.frame(true, false);
        assert_eq!(game.news, [News::NoReplay]);
        // held on it starts nothing once a replay plays
        game.frame(true, true);
        assert_eq!(game.news, [News::NoReplay]);
        assert!(game.pairs.stage.is_none());
    }

    #[test]
    fn a_press_a_replay_that_is_left_or_moved_ends_it_with_the_check_on() {
        for (name, plays, pressed, moved) in [
            ("pressed", true, true, 0.0),
            ("left", false, false, 0.0),
            ("moved", true, false, 5.0),
        ] {
            // before a moment, in it with the check and without, and in the turns
            for frames in [160, 300, 365, 1_700] {
                let mut game = Game::new(9.0);
                game.frame(true, true);
                for _ in 0..frames {
                    game.frame(false, true);
                }
                let stands = matches!(game.pairs.stage, Some(Stage::Standing { .. }));
                game.at += moved;
                game.frame(pressed, plays);
                if moved > 0.0 && stands {
                    // it stands by itself, and the jump shows as it goes on
                    continue;
                }
                assert_eq!(game.news.last(), Some(&News::Stopped), "{name} {frames}");
                assert!(game.check && game.pairs.stage.is_none(), "{name} {frames}");
                // one that still plays goes on
                assert!(!plays || game.pace > 0.9, "{name} {frames}");
            }
        }
    }

    #[test]
    fn it_starts_with_the_check_on_once_the_world_is_there() {
        let mut game = Game::new(9.0);
        // somebody left it off
        game.check = false;
        game.open = 3_000;
        game.frame(true, true);
        assert!(game.check);
        for _ in 0..600 {
            game.frame(false, true);
        }
        assert!(game.at < 0.02 && game.pictures.is_empty(), "{}", game.at);
        game.open = 0;
        for _ in 0..90 {
            game.frame(false, true);
        }
        assert!(game.at > 0.2, "{}", game.at);
    }

    #[test]
    fn a_replay_was_moved_once_it_went_more_than_a_second() {
        let at = |at| Playing { at, length: 9.0 };
        for (now, last, moved) in [
            (3.0, 2.0, false),
            (3.1, 2.0, true),
            (2.0, 3.0, false),
            (2.0, 3.1, true),
        ] {
            assert_eq!(is_moved(at(now), last), moved, "{last} to {now}");
        }
    }

    #[test]
    fn a_replay_has_its_last_moment_before_it_starts_over() {
        for (length, moment) in [(9.0, 8), (8.5, 8), (8.4, 6), (1.0, 0), (165.0, 164)] {
            assert_eq!(last_moment(length), moment, "{length} s");
        }
    }
}
