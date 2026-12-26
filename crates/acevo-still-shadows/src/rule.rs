//! Which pictures of the sun's shadows are drawn anew, and what came of it.

use std::time::Duration;

use acevo_hook::still_shadows::{Choice, Look, Unfit};

/// Every so many frames the nearest picture is drawn anew, and each of the
/// others every so many.
const NEAREST: u64 = 3;
const OTHERS: u64 = 6;

/// The frames in which the others have their turns, by their number after
/// the nearest. None of them is a frame of the nearest or of another.
const TURNS: [u64; 3] = [1, 4, 2];

/// Where the turns of all take longer than this, they are made shorter.
const SLOW: Duration = Duration::from_millis(100);

/// A picture this old is drawn anew whoever's turn it is.
const OLD: Duration = Duration::from_millis(200);

/// How far the light may turn before a picture is drawn anew, in degrees. A
/// tree of 30 m has its shadow's end 3 cm away by then.
const TURNED: f64 = 0.05;

/// Why a picture was drawn anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Turn,
    /// The camera has moved out of its box.
    Camera,
    Light,
    /// There was none.
    None,
    Old,
}

/// The turns of a session, and its counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turns {
    frame: u64,
    /// When the turns of all began the last time, and whether they are short
    /// ones now.
    began: Option<Duration>,
    slow: bool,
    counts: Counts,
    told: Vec<Unfit>,
}

/// What became of the pictures of a session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    /// The frames that had the mod's way, and the ones that had the game's
    /// since the pictures were not ready or a test asked for it.
    frames: u64,
    unready: u64,
    rested: u64,
    kept: u64,
    turn: u64,
    camera: u64,
    light: u64,
    none: u64,
    old: u64,
}

impl Turns {
    pub const fn new() -> Turns {
        Turns {
            frame: 0,
            began: None,
            slow: false,
            counts: Counts {
                frames: 0,
                unready: 0,
                rested: 0,
                kept: 0,
                turn: 0,
                camera: 0,
                light: 0,
                none: 0,
                old: 0,
            },
            told: Vec::new(),
        }
    }

    /// What becomes of a picture. Each frame asks for all of its pictures,
    /// the nearest first.
    pub fn choose(&mut self, look: &Look) -> Choice {
        if look.picture == 0 {
            self.frame_begins(look);
        }
        if look.rests || !look.ready {
            return Choice::Game;
        }
        let Some(why) = self.why(look) else {
            self.counts.kept += 1;
            return Choice::Keep;
        };
        let count = match why {
            Why::Turn => &mut self.counts.turn,
            Why::Camera => &mut self.counts.camera,
            Why::Light => &mut self.counts.light,
            Why::None => &mut self.counts.none,
            Why::Old => &mut self.counts.old,
        };
        *count += 1;
        Choice::Anew
    }

    fn frame_begins(&mut self, look: &Look) {
        self.frame += 1;
        if self.frame.is_multiple_of(OTHERS) {
            let took = self.began.map(|began| look.at.saturating_sub(began));
            self.slow = took.is_some_and(|took| took > SLOW);
            self.began = Some(look.at);
        }
        let count = if look.rests {
            &mut self.counts.rested
        } else if look.ready {
            &mut self.counts.frames
        } else {
            &mut self.counts.unready
        };
        *count += 1;
    }

    /// Why the picture is drawn anew, or nothing where the kept one does.
    fn why(&self, look: &Look) -> Option<Why> {
        let Some(held) = look.held else {
            return Some(Why::None);
        };
        if !held.inside {
            return Some(Why::Camera);
        }
        if held.turned > TURNED {
            return Some(Why::Light);
        }
        if held.age > OLD {
            return Some(Why::Old);
        }
        self.due(look).then_some(Why::Turn)
    }

    fn due(&self, look: &Look) -> bool {
        if self.slow {
            // one after another, and never two in one frame
            let all = u64::try_from(look.pictures).unwrap_or_default();
            let own = u64::try_from(look.picture).unwrap_or_default();
            return self.frame % all.max(NEAREST) == own;
        }
        match look.picture.checked_sub(1) {
            None => self.frame.is_multiple_of(NEAREST),
            Some(other) => TURNS
                .get(other)
                .is_none_or(|turn| self.frame % OTHERS == *turn),
        }
    }

    /// Whether this reason is to be told, which it is once.
    pub fn tells(&mut self, why: Unfit) -> bool {
        // a size or a number of eyes that is new is worth a line, a handful of them at most
        let new = self.told.len() < 8 && !self.told.contains(&why);
        if new {
            self.told.push(why);
        }
        new
    }

    /// The line for the end of the log, or nothing where no shadow was
    /// drawn.
    pub fn summary(&self) -> Option<String> {
        let Counts {
            frames,
            unready,
            rested,
            kept,
            turn,
            camera,
            light,
            none,
            old,
        } = self.counts;
        if self.frame == 0 {
            return None;
        }
        let anew = turn + camera + light + none + old;
        Some(format!(
            "in {frames} frames {kept} pictures of the sun's shadows were kept and {anew} drawn anew, {turn} in their turn, {camera} for the camera, {light} for the light, {none} where there was none and {old} too old. The game had its own way in {unready} frames without the mod's pictures and in {rested} of a test"
        ))
    }
}

#[cfg(test)]
mod tests {
    use acevo_hook::still_shadows::Held;

    use super::*;

    const HELD: Held = Held {
        age: Duration::from_millis(50),
        inside: true,
        turned: 0.0,
    };

    fn look(picture: usize, pictures: usize, at: Duration) -> Look {
        Look {
            picture,
            pictures,
            at,
            held: Some(HELD),
            ready: true,
            rests: false,
        }
    }

    /// Which pictures each of these frames draws anew, in turns alone.
    fn drawn(turns: &mut Turns, pictures: usize, step: Duration, frames: u32) -> Vec<Vec<usize>> {
        let mut at = Duration::ZERO;
        (0..frames)
            .map(|_| {
                at += step;
                (0..pictures)
                    .filter(|&picture| turns.choose(&look(picture, pictures, at)) == Choice::Anew)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn the_nearest_comes_every_third_frame_and_the_others_every_sixth() {
        let fast = Duration::from_millis(14);
        let own = |pictures| drawn(&mut Turns::new(), pictures, fast, 12);
        let three: [&[usize]; 6] = [&[1], &[], &[0], &[2], &[], &[0]];
        assert_eq!(own(3), three.repeat(2));
        let four: [&[usize]; 6] = [&[1], &[3], &[0], &[2], &[], &[0]];
        assert_eq!(own(4), four.repeat(2));
        let two: [&[usize]; 6] = [&[1], &[], &[0], &[], &[], &[0]];
        assert_eq!(own(2), two.repeat(2));
    }

    #[test]
    fn slow_frames_make_the_turns_shorter() {
        let slow = Duration::from_millis(33);
        // the first six frames only show how slow they are, and so do the next
        let skipped = |pictures| {
            let mut turns = Turns::new();
            drawn(&mut turns, pictures, slow, 12);
            assert!(turns.slow);
            drawn(&mut turns, pictures, slow, 5)
        };
        // frame 13 and on
        let three: [&[usize]; 5] = [&[1], &[2], &[0], &[1], &[2]];
        assert_eq!(skipped(3), three);
        let four: [&[usize]; 5] = [&[1], &[2], &[3], &[0], &[1]];
        assert_eq!(skipped(4), four);
        // and once they are fast again the turns are the long ones
        let mut turns = Turns::new();
        drawn(&mut turns, 3, slow, 12);
        let mut at = Duration::from_millis(33 * 12);
        for _ in 0..6 {
            at += Duration::from_millis(14);
            turns.choose(&look(0, 3, at));
        }
        assert!(!turns.slow);
    }

    #[test]
    fn six_frames_in_a_tenth_of_a_second_are_not_slow() {
        for (took, slow) in [(100, false), (101, true)] {
            let mut turns = Turns::new();
            for frame in 1..=12_u64 {
                let at = if frame < 12 { 1000 } else { 1000 + took };
                turns.choose(&look(0, 3, Duration::from_millis(at)));
            }
            assert_eq!(turns.slow, slow, "{took} ms");
        }
    }

    #[test]
    fn a_picture_that_no_longer_fits_does_not_wait_for_its_turn() {
        let anew = |held: Option<Held>| {
            let mut turns = Turns::new();
            // the first frame is the second picture's turn and nobody else's
            let at = Duration::from_millis(14);
            turns.choose(&look(0, 3, at));
            let own = Look {
                held,
                ..look(2, 3, at)
            };
            (turns.choose(&own), turns.counts)
        };
        let still = Counts {
            frames: 1,
            kept: 1,
            ..Counts::default()
        };
        let kept = |held| {
            assert_eq!(
                anew(Some(held)),
                (Choice::Keep, Counts { kept: 2, ..still })
            );
        };
        kept(HELD);
        kept(Held {
            turned: 0.05,
            ..HELD
        });
        kept(Held {
            age: Duration::from_millis(200),
            ..HELD
        });
        let cases = [
            (None, Counts { none: 1, ..still }),
            (
                Some(Held {
                    inside: false,
                    ..HELD
                }),
                Counts { camera: 1, ..still },
            ),
            (
                Some(Held {
                    turned: 0.051,
                    ..HELD
                }),
                Counts { light: 1, ..still },
            ),
            (
                Some(Held {
                    age: Duration::from_millis(201),
                    ..HELD
                }),
                Counts { old: 1, ..still },
            ),
        ];
        for (held, counts) in cases {
            assert_eq!(anew(held), (Choice::Anew, counts), "{held:?}");
        }
    }

    #[test]
    fn the_game_has_its_own_way_in_a_test_and_without_pictures() {
        let mut turns = Turns::new();
        let own = look(0, 3, Duration::ZERO);
        let rests = Look { rests: true, ..own };
        assert_eq!(turns.choose(&rests), Choice::Game);
        let unready = Look {
            ready: false,
            ..own
        };
        for picture in [0, 1] {
            let own = Look { picture, ..unready };
            assert_eq!(turns.choose(&own), Choice::Game);
        }
        let counts = Counts {
            rested: 1,
            unready: 1,
            ..Counts::default()
        };
        assert_eq!(turns.counts, counts);
    }

    #[test]
    fn a_reason_is_told_once() {
        let mut turns = Turns::new();
        assert!(turns.tells(Unfit::Eyes(2)));
        assert!(!turns.tells(Unfit::Eyes(2)));
        assert!(turns.tells(Unfit::Size(4096.0)));
        // sizes that never end do not fill the log
        let sizes = (0..20_u8).map(|size| Unfit::Size(f32::from(size) + 0.5));
        assert_eq!(sizes.filter(|&size| turns.tells(size)).count(), 6);
    }

    #[test]
    fn the_summary_says_what_became_of_each_picture() {
        let mut turns = Turns::new();
        assert_eq!(turns.summary(), None);
        turns.frame = 1;
        turns.counts = Counts {
            frames: 100,
            unready: 7,
            rested: 8,
            kept: 200,
            turn: 60,
            camera: 5,
            light: 4,
            none: 3,
            old: 2,
        };
        assert_eq!(
            turns.summary().unwrap(),
            "in 100 frames 200 pictures of the sun's shadows were kept and 74 drawn anew, 60 in their turn, 5 for the camera, 4 for the light, 3 where there was none and 2 too old. The game had its own way in 7 frames without the mod's pictures and in 8 of a test"
        );
    }
}
