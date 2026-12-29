//! Holds the speed of two passes against each other, the whole drive and
//! place by place. A place is two seconds of the replay, and its speed the
//! frame in the middle of its frames by length, which a single long one does
//! not move.

use std::collections::{BTreeMap, BTreeSet};

use crate::frames::{amount, sorted};
use crate::replay::pass::{Frame, view_at};

/// How long a place is, in seconds of the replay.
pub const PLACE: f64 = 2.0;

/// How far the camera of two passes may lie apart where their speed is
/// compared, in metres and degrees. A camera that swings behind the car
/// swings a little differently at another frame rate.
const NEAR: (f64, f64) = (2.0, 5.0);

/// The share of a place's frames that may show another view, such as the one
/// around a cut between two cameras.
const ELSEWHERE: f64 = 0.1;

/// The length of a frame at 80 frames a second.
const AT_80: f64 = 12.5;

/// The speed of a whole pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whole {
    pub fps: f64,
    /// The frame rate over the slowest hundredth of the frames.
    pub low: f64,
    /// The share of the frames that took longer than one of 80 a second.
    pub under_80: f64,
    pub longest_ms: f64,
}

/// One place in both passes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The second of the replay it starts at.
    pub start: f64,
    pub old_ms: f64,
    pub new_ms: f64,
}

/// What holding two passes against each other gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Speed {
    pub compared: usize,
    /// The places only one pass has or whose cameras differ.
    pub left_out: usize,
    /// How much the places of two passes of one version usually differ at
    /// most, in milliseconds.
    pub by_itself: f64,
    /// The places that got slower or faster by more than that, the most
    /// changed first.
    pub slower: Vec<Place>,
    pub faster: Vec<Place>,
}

/// How much something may differ before it counts as a change: by as much as
/// it did between two passes of one version, and by as much as 19 of 20 such
/// things did.
#[derive(Clone, Debug, Default)]
pub struct Allowance {
    own: BTreeMap<u64, f64>,
    pub usual: f64,
}

impl Allowance {
    pub fn new(own: BTreeMap<u64, f64>) -> Allowance {
        let sorted = sorted(own.values().copied());
        // the first past 19 of 20
        let usual = sorted.get(sorted.len().saturating_mul(95) / 100);
        Allowance {
            usual: usual.copied().unwrap_or_default(),
            own,
        }
    }

    /// What the thing of this number may differ by.
    pub fn of(&self, number: u64) -> f64 {
        self.own
            .get(&number)
            .copied()
            .unwrap_or_default()
            .max(self.usual)
    }
}

/// The speed of a whole pass, nothing for one with no timed frame.
pub fn whole(frames: &[Frame]) -> Option<Whole> {
    let ms = sorted(frames.iter().filter_map(|frame| frame.ms));
    let longest_ms = *ms.last()?;
    let count = ms.len();
    let slowest = ms.get(count.saturating_mul(99) / 100..).unwrap_or_default();
    let rate = |ms: &[f64]| 1000.0 * amount(ms.len()) / ms.iter().sum::<f64>();
    let under_80 = ms.iter().filter(|&&ms| ms > AT_80).count();
    Some(Whole {
        fps: rate(&ms),
        low: rate(slowest),
        under_80: amount(under_80) / amount(count),
        longest_ms,
    })
}

/// The frames of a pass by the place they show. One the pass drove less than
/// half of is none.
fn by_place(frames: &[Frame]) -> BTreeMap<u64, Vec<&Frame>> {
    let mut places: BTreeMap<u64, Vec<&Frame>> = BTreeMap::new();
    for frame in frames {
        places.entry(number(frame.at)).or_default().push(frame);
    }
    places.retain(|_, frames| {
        let first = frames.first().map_or(0.0, |frame| frame.at);
        let last = frames.last().map_or(0.0, |frame| frame.at);
        last - first >= PLACE / 2.0
    });
    places
}

/// The number of the place a second of the replay lies in.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a replay is 1,000 s long at most, and a second below 0 saturates to the first place"
)]
fn number(at: f64) -> u64 {
    (at / PLACE) as u64
}

/// The frame in the middle of a place's by length.
fn typical(frames: &[&Frame]) -> Option<f64> {
    let ms = sorted(frames.iter().filter_map(|frame| frame.ms));
    ms.get(ms.len() / 2).copied()
}

/// Whether the camera of `other` saw what these frames show.
fn same_view(frames: &[&Frame], other: &[Frame]) -> bool {
    let (metres, degrees) = NEAR;
    let elsewhere = frames
        .iter()
        .filter(|frame| {
            let views = frame.view.zip(view_at(other, frame.at));
            !views.is_some_and(|(one, other)| one.is_near(&other, metres, degrees))
        })
        .count();
    amount(elsewhere) <= ELSEWHERE * amount(frames.len())
}

/// The places both passes have with one view, and how many they do not.
fn shared(old: &[Frame], new: &[Frame]) -> (BTreeMap<u64, Place>, usize) {
    let (old_places, new_places) = (by_place(old), by_place(new));
    let numbers: BTreeSet<u64> = old_places
        .keys()
        .chain(new_places.keys())
        .copied()
        .collect();
    let mut places = BTreeMap::new();
    for number in &numbers {
        if let Some((old_frames, new_frames)) = old_places.get(number).zip(new_places.get(number))
            && same_view(new_frames, old)
            && let Some((old_ms, new_ms)) = typical(old_frames).zip(typical(new_frames))
        {
            let start = new_frames
                .first()
                .map_or(0.0, |frame| (frame.at / PLACE).floor() * PLACE);
            places.insert(
                *number,
                Place {
                    start,
                    old_ms,
                    new_ms,
                },
            );
        }
    }
    let left_out = numbers.len().saturating_sub(places.len());
    (places, left_out)
}

impl Place {
    /// How much slower the new pass is here, in milliseconds a frame.
    fn slower_by(&self) -> f64 {
        self.new_ms - self.old_ms
    }
}

/// Holds `new` against `old`, with a second pass of the old version for what
/// differs by itself.
pub fn compare(old: &[Frame], again: Option<&[Frame]>, new: &[Frame]) -> Speed {
    let own = again.map_or_else(BTreeMap::new, |again| shared(old, again).0);
    let allowance = Allowance::new(
        own.iter()
            .map(|(&number, place)| (number, place.slower_by().abs()))
            .collect(),
    );
    let (places, left_out) = shared(old, new);
    let mut changed: Vec<Place> = places
        .iter()
        .filter(|&(&number, place)| place.slower_by().abs() > allowance.of(number))
        .map(|(_, place)| *place)
        .collect();
    changed.sort_by(|one, other| other.slower_by().abs().total_cmp(&one.slower_by().abs()));
    let (slower, faster) = changed
        .into_iter()
        .partition(|place| place.slower_by().is_sign_positive());
    Speed {
        compared: places.len(),
        left_out,
        by_itself: allowance.usual,
        slower,
        faster,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::pass::View;

    /// A pass of a minute at 25 m/s, each frame as long as `ms` says for the
    /// second it shows.
    fn pass(ms: impl Fn(f64) -> f64) -> Vec<Frame> {
        let mut frames = Vec::new();
        let mut at = 0.0;
        while at < 60.0 {
            let ms = ms(at);
            at += ms / 1000.0;
            frames.push(Frame {
                counter: 0,
                ms: Some(ms),
                at,
                view: Some(View {
                    place: [at * 25.0, 0.0, 0.0],
                    ahead: [1.0, 0.0, 0.0],
                    angle: 60.0,
                }),
            });
        }
        frames
    }

    /// The lengths alternate by a millisecond, as a game's do.
    fn steady(base: f64) -> Vec<Frame> {
        let even = std::cell::Cell::new(false);
        pass(move |_| {
            even.set(!even.get());
            if even.get() { base } else { base + 1.0 }
        })
    }

    fn starts(places: &[Place]) -> Vec<f64> {
        places.iter().map(|place| place.start).collect()
    }

    fn close(one: f64, other: f64) -> bool {
        (one - other).abs() < 0.01
    }

    #[test]
    fn the_whole_drive_s_figures_are_those_of_its_frames() {
        // 198 frames of 10 ms and two of 60 and 40
        let mut frames = pass(|_| 10.0);
        frames.truncate(200);
        frames[20].ms = Some(60.0);
        frames[90].ms = Some(40.0);
        let whole = whole(&frames).unwrap();
        assert!(close(whole.fps, 200.0 / 2.08), "{whole:?}");
        assert!(close(whole.low, 20.0), "{whole:?}");
        assert!(close(whole.under_80, 0.01), "{whole:?}");
        assert!(close(whole.longest_ms, 60.0), "{whole:?}");
    }

    #[test]
    fn a_frame_of_exactly_80_a_second_is_not_under_it() {
        let whole = whole(&pass(|at| if at < 30.0 { 12.5 } else { 12.6 })).unwrap();
        assert!((whole.under_80 - 0.5).abs() < 0.01, "{whole:?}");
    }

    #[test]
    fn a_pass_with_no_timed_frame_has_no_speed() {
        assert_eq!(whole(&[]), None);
        let mut first = pass(|_| 10.0);
        first.truncate(1);
        first[0].ms = None;
        assert_eq!(whole(&first), None);
    }

    #[test]
    fn two_equal_passes_have_no_slower_or_faster_place() {
        let speed = compare(&steady(14.0), Some(&steady(14.0)), &steady(14.0));
        assert_eq!(speed.compared, 30);
        assert_eq!(speed.left_out, 0);
        assert!(speed.by_itself < 0.01);
        assert_eq!(speed.slower, []);
        assert_eq!(speed.faster, []);
    }

    #[test]
    fn a_slow_and_a_fast_place_planted_on_purpose_are_found_where_they_are() {
        let old = pass(|_| 14.0);
        let new = pass(|at| match at {
            20.0..22.0 => 18.0,
            40.0..42.0 => 15.0,
            50.0..52.0 => 11.0,
            _ => 14.0,
        });
        let speed = compare(&old, Some(&old), &new);
        assert_eq!(starts(&speed.slower), [20.0, 40.0]);
        assert_eq!(starts(&speed.faster), [50.0]);
        assert!(close(speed.slower[0].old_ms, 14.0));
        assert!(close(speed.slower[0].new_ms, 18.0));
        assert!(close(speed.faster[0].new_ms, 11.0));
    }

    #[test]
    fn what_differs_no_more_than_two_passes_of_one_version_is_no_change() {
        let old = pass(|_| 14.0);
        // the second pass of the old version was slower at one place and a little slower all over
        let again = pass(|at| {
            if (20.0..22.0).contains(&at) {
                17.0
            } else {
                14.5
            }
        });
        let new = pass(|at| match at {
            20.0..22.0 => 16.5,
            40.0..42.0 => 14.4,
            50.0..52.0 => 14.8,
            _ => 14.0,
        });
        let speed = compare(&old, Some(&again), &new);
        assert!(close(speed.by_itself, 0.5), "{}", speed.by_itself);
        assert_eq!(starts(&speed.slower), [50.0]);
        assert_eq!(speed.faster, []);
    }

    #[test]
    fn one_long_frame_does_not_make_a_place_slow() {
        let old = pass(|_| 14.0);
        let hitch = std::cell::Cell::new(true);
        let new = pass(|at| {
            if at > 20.5 && hitch.take() {
                200.0
            } else {
                14.0
            }
        });
        let speed = compare(&old, Some(&old), &new);
        assert_eq!(speed.slower, []);
    }

    #[test]
    fn a_stretch_where_the_cameras_differ_is_left_out() {
        let old = pass(|_| 14.0);
        let mut new = pass(|at| {
            if (20.0..24.0).contains(&at) {
                30.0
            } else {
                14.0
            }
        });
        for frame in &mut new {
            // the driver looked from another camera for four seconds
            if (20.0..24.0).contains(&frame.at)
                && let Some(view) = &mut frame.view
            {
                view.place[1] += 10.0;
            }
        }
        let speed = compare(&old, None, &new);
        assert_eq!(speed.left_out, 2);
        assert_eq!(speed.compared, 28);
        assert_eq!(speed.slower, []);
    }

    #[test]
    fn a_single_frame_with_another_view_leaves_its_place_in() {
        let old = pass(|_| 14.0);
        let mut new = pass(|_| 14.0);
        if let Some(view) = &mut new[1000].view {
            view.ahead = [0.0, 0.0, 1.0];
        }
        assert_eq!(compare(&old, None, &new).left_out, 0);
    }

    #[test]
    fn what_only_one_pass_drove_is_left_out() {
        let old = pass(|_| 14.0);
        let mut new = pass(|_| 14.0);
        // the driver stopped the pass after 30 s
        new.retain(|frame| frame.at < 30.0);
        let speed = compare(&old, None, &new);
        assert_eq!((speed.compared, speed.left_out), (15, 15));
    }

    #[test]
    fn an_allowance_is_a_thing_s_own_and_at_least_the_usual_one() {
        // 99 things that differ by a hundredth of their number, and one by a lot
        let mut own: BTreeMap<u64, f64> = (0..99_u32)
            .map(|number| (u64::from(number), f64::from(number) / 100.0))
            .collect();
        own.insert(99, 20.0);
        let allowance = Allowance::new(own);
        assert!(close(allowance.usual, 0.95));
        assert!(close(allowance.of(3), 0.95));
        assert!(close(allowance.of(98), 0.98));
        assert!(close(allowance.of(99), 20.0));
        // one the two passes do not both have
        assert!(close(allowance.of(1000), 0.95));
        assert!(Allowance::default().of(7) <= 0.0);
        assert!(Allowance::new(BTreeMap::new()).usual <= 0.0);
        assert!(close(Allowance::new([(0, 3.0)].into()).usual, 3.0));
    }
}
