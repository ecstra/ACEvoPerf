//! Every long frame of a drive and what held it up. A step of the game's own
//! thread is held against what it usually takes in the same drive, so what is
//! always slow is no cause of a long frame.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use crate::drive::stays;
use crate::figures::{amount, sorted};
use crate::report::if_there;
use crate::session::card::Card;
use crate::session::cars::Drive;
use crate::session::frames::{Frame, is_wait, step_name};
use crate::session::{Session, SessionError, Watch};

/// A step has to take so many milliseconds more than usual to be named.
const MORE: f64 = 1.0;

/// How many steps of a frame are named.
const NAMED: usize = 3;

/// How long the ground's job or the placing of a texture has to take to be
/// named beside a frame, in milliseconds.
const BESIDE: f64 = 5.0;

/// Lists the frames of a session's drives that took longer than `over`
/// milliseconds. Frames near a pause, a load or a stop do not count.
pub fn run(folder: &Path, over: f64, out: &mut dyn Write) -> Result<(), SessionError> {
    let session = Session::open(folder)?;
    let frames = session.frames()?;
    let card = if_there(session.card(&frames), out)?;
    let drive = Drive::of(&session.physics()?);
    let mut beside: Vec<Work> = Vec::new();
    for job in session.ground()? {
        beside.push(Work::new("the ground was laid out", job.at, job.ms));
    }
    for (end, ms) in session.placings()? {
        beside.push(Work::new("a texture was placed", end - ms / 1000.0, ms));
    }
    beside.retain(|work| work.ms >= BESIDE);
    for stay in stays(&session)? {
        let steady: Vec<(usize, &Frame)> = frames
            .iter()
            .enumerate()
            .filter(|(_, frame)| stay.span.has(frame.at) && drive.drives_on(frame.at))
            .collect();
        if steady.is_empty() {
            continue;
        }
        let long: Vec<(usize, &Frame)> = steady
            .iter()
            .filter(|(_, frame)| frame.ms > over)
            .copied()
            .collect();
        let minutes = steady.iter().map(|(_, frame)| frame.ms).sum::<f64>() / 60_000.0;
        writeln!(
            out,
            "{}, {} frames over {over:.0} ms in {:.1} minutes of steady driving, {:.1} a minute",
            stay.name,
            long.len(),
            minutes,
            amount(long.len()) / minutes
        )?;
        let usual = Usual::of(&steady, card.as_ref());
        let mut causes: BTreeMap<String, usize> = BTreeMap::new();
        for (number, frame) in long {
            let found = usual.causes(number, frame, card.as_ref());
            let first = found
                .first()
                .map_or("nothing by itself", |cause| &cause.name);
            let count = causes.entry(first.to_owned()).or_default();
            *count = count.saturating_add(1);
            write_frame(frame, &found, &beside, out)?;
        }
        let mut causes: Vec<(String, usize)> = causes.into_iter().collect();
        causes.sort_by(|(_, one), (_, other)| other.cmp(one));
        for (cause, count) in causes {
            writeln!(out, "  {count:>4} times  {cause}")?;
        }
    }
    Ok(())
}

/// Something another thread did, from this second of the day on.
struct Work {
    what: &'static str,
    from: f64,
    ms: f64,
}

impl Work {
    fn new(what: &'static str, from: f64, ms: f64) -> Work {
        Work { what, from, ms }
    }

    fn is_beside(&self, frame: &Frame) -> bool {
        let end = |from: f64, ms: f64| from + ms / 1000.0;
        self.from < end(frame.at, frame.ms) && frame.at < end(self.from, self.ms)
    }
}

/// What took longer in a frame than it usually does, and by how much.
#[derive(Clone, Debug, PartialEq)]
struct Cause {
    name: String,
    more: f64,
}

/// What each step takes in the frame in the middle of a drive.
struct Usual {
    thread: BTreeMap<u32, f64>,
    card: BTreeMap<usize, f64>,
}

impl Usual {
    fn of(frames: &[(usize, &Frame)], card: Option<&Card>) -> Usual {
        let mut thread: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
        let mut of_card: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        for &(number, frame) in frames {
            for &(place, ms) in &frame.steps {
                thread.entry(place).or_default().push(ms);
            }
            for (step, ms) in card.iter().flat_map(|card| card.frame(number)) {
                of_card.entry(step).or_default().push(ms);
            }
        }
        let count = frames.len();
        Usual {
            thread: middles(thread, count),
            card: middles(of_card, count),
        }
    }

    /// The steps of the thread that took longer in this frame, the longest
    /// first. A wait for the card is put down to the card's own step.
    fn causes(&self, number: usize, frame: &Frame, card: Option<&Card>) -> Vec<Cause> {
        let mut steps: Vec<(u32, f64)> = frame
            .steps
            .iter()
            .map(|(place, ms)| (*place, ms - self.thread.get(place).unwrap_or(&0.0)))
            .filter(|&(_, more)| more >= MORE)
            .collect();
        steps.sort_by(|(_, one), (_, other)| other.total_cmp(one));
        steps
            .into_iter()
            .take(NAMED)
            .map(|(place, more)| {
                let of_card = card.filter(|_| is_wait(place));
                let blamed = of_card.and_then(|card| self.slow_step(number, card));
                let name = blamed.map_or_else(
                    || step_name(place),
                    |step| format!("{}, whose {step} took longer", step_name(place)),
                );
                Cause { name, more }
            })
            .collect()
    }

    /// The step of the card that took the most longer than usual in this frame
    /// or the one before, whose work the thread waits for.
    fn slow_step<'a>(&self, number: usize, card: &'a Card) -> Option<&'a str> {
        let numbers = [number.checked_sub(1), Some(number)];
        numbers
            .into_iter()
            .flatten()
            .flat_map(|number| card.frame(number))
            .map(|(step, ms)| (step, ms - self.card.get(&step).unwrap_or(&0.0)))
            .filter(|&(_, more)| more >= MORE)
            .max_by(|(_, one), (_, other)| one.total_cmp(other))
            .map(|(step, _)| card.name(step))
    }
}

/// The middle of each step over so many frames, where a frame without the
/// step spent nothing in it.
fn middles<K: Ord>(steps: BTreeMap<K, Vec<f64>>, frames: usize) -> BTreeMap<K, f64> {
    steps
        .into_iter()
        .map(|(step, ms)| {
            let without = frames.saturating_sub(ms.len());
            let middle = (frames / 2).checked_sub(without);
            let ms = sorted(ms);
            let middle = middle.and_then(|middle| ms.get(middle)).copied();
            (step, middle.unwrap_or_default())
        })
        .collect()
}

fn write_frame(
    frame: &Frame,
    causes: &[Cause],
    beside: &[Work],
    out: &mut dyn Write,
) -> Result<(), SessionError> {
    write!(out, "  {}  {:>4.0} ms", Watch(frame.at), frame.ms)?;
    for (Cause { name, more }, before) in causes.iter().zip(["  ", ", ", ", "]) {
        write!(out, "{before}{more:.1} more {name}")?;
    }
    for work in beside.iter().filter(|work| work.is_beside(frame)) {
        write!(out, ", beside it {} for {:.0} ms", work.what, work.ms)?;
    }
    writeln!(out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;
    use crate::session::cars::tests::{along, step_bytes};
    use crate::session::tests::{Folder, counter};

    /// Ten seconds of frames of 10 ms, 4 of them in the wait for the ground
    /// and 2 in the one for the card, whose sky takes 1 ms. The car drives
    /// from the first second to the last.
    struct Drives {
        /// When each starts, its length, both waits and the sky.
        frames: Vec<(i64, [f64; 3], f64)>,
        ground: String,
        placings: String,
    }

    impl Drives {
        fn new() -> Drives {
            let mut drives = Drives {
                frames: Vec::new(),
                ground: "counter,frame_us,all,steps\n".to_owned(),
                placings: "end_counter,tiles,stretches,regions,took_ms,longest_ms,parts\n"
                    .to_owned(),
            };
            for frame in 0..100_u32 {
                drives.frame(f64::from(frame) * 0.1, [10.0, 4.0, 2.0], 1.0);
            }
            drives
        }

        fn frame(&mut self, at: f64, ms: [f64; 3], sky: f64) {
            self.frames.push((counter(at), ms, sky));
        }

        fn said(&mut self, name: &str, over: f64) -> String {
            self.frames.sort_by_key(|&(start, _, _)| start);
            let mut steps = "counter,frame_us,all,steps\n".to_owned();
            let mut lists = "start_counter,end_counter,gpu_ms,queue,step\n".to_owned();
            for (start, ms, sky) in &self.frames {
                let [ms, ground, card] = ms.map(|ms| ms * 1000.0);
                writeln!(steps, "{start},{ms},1,9D7839:{ground} 1F1C285:{card}").unwrap();
                writeln!(lists, "{start},{start},{sky},q,sky #1").unwrap();
            }
            let diag = "counter,time,video_used_mb,video_budget_mb,commit_mb\n\
                        90000000,10:00:00.000,,,\n90000000,10:00:00.000,,,\n\
                        190000000,10:00:10.000,,,\n";
            let mut cars = Vec::new();
            for second in 0..10 {
                let at = counter(f64::from(second) + 0.5);
                cars.extend(step_bytes(at, 0.0, 1, Some(along(0.0, 30.0))));
            }
            let folder = Folder::with(
                name,
                &[
                    ("acevo_diag.csv", diag.as_bytes()),
                    ("acevo_steps.csv", steps.as_bytes()),
                    ("gpu_steps.csv", lists.as_bytes()),
                    ("acevo_ground_steps.csv", self.ground.as_bytes()),
                    ("acevo_placings.csv", self.placings.as_bytes()),
                    ("acevo_cars.bin", &cars),
                ],
            );
            let mut out = Vec::new();
            run(&folder.0, over, &mut out).unwrap();
            String::from_utf8(out).unwrap()
        }
    }

    #[test]
    fn a_long_frame_names_what_took_longer_than_usual() {
        let mut drives = Drives::new();
        drives.frame(4.05, [30.0, 20.0, 4.5], 1.0);
        drives.frame(5.05, [28.0, 4.5, 20.0], 15.0);
        // near the start of the drive and near its end
        drives.frame(1.05, [80.0, 70.0, 2.0], 1.0);
        drives.frame(8.05, [80.0, 70.0, 2.0], 1.0);
        writeln!(drives.ground, "{},6000,1,", counter(4.045)).unwrap();
        writeln!(drives.ground, "{},4000,1,", counter(4.045)).unwrap();
        writeln!(drives.placings, "{},1,1,1,9.0,9.0,1:9.0", counter(5.055)).unwrap();
        writeln!(drives.placings, "{},1,1,1,9.0,9.0,1:9.0", counter(5.045)).unwrap();
        assert_eq!(
            drives.said("hitches", 25.0),
            "\
the session, 2 frames over 25 ms in 0.0 minutes of steady driving, 182.4 a minute
  10:00:04    30 ms  16.0 more waiting for the ground, 2.5 more waiting for the graphics card, beside it the ground was laid out for 6 ms
  10:00:05    28 ms  18.0 more waiting for the graphics card, whose sky took longer, beside it a texture was placed for 9 ms
     1 times  waiting for the graphics card, whose sky took longer
     1 times  waiting for the ground
"
        );
        // the shorter one took no longer than that
        let more = drives.said("hitches-all", 28.0);
        assert!(
            more.starts_with("the session, 1 frames over 28 ms"),
            "{more}"
        );
    }

    #[test]
    fn a_frame_with_no_step_that_took_longer_says_so_in_the_count() {
        let mut drives = Drives::new();
        drives.frame(4.05, [30.0, 4.0, 2.0], 1.0);
        let text = drives.said("hitches-unknown", 25.0);
        assert!(
            text.contains("  10:00:04    30 ms\n     1 times  nothing by itself\n"),
            "{text}"
        );
    }

    #[test]
    fn a_millisecond_more_and_five_beside_it_are_enough_to_be_named() {
        let mut drives = Drives::new();
        drives.frame(4.05, [30.0, 5.0, 2.5], 1.0);
        drives.frame(5.05, [28.0, 4.0, 20.0], 2.0);
        writeln!(drives.ground, "{},5000,1,", counter(4.055)).unwrap();
        let text = drives.said("hitches-least", 25.0);
        assert!(text.contains("whose sky took longer\n"), "{text}");
        let line = "  10:00:04    30 ms  1.0 more waiting for the ground, beside it the ground was laid out for 5 ms\n";
        assert!(text.contains(line), "{text}");
    }

    #[test]
    fn what_ends_as_a_frame_starts_is_not_beside_it() {
        let frame = Frame {
            counter: 0,
            at: 2.0,
            ms: 500.0,
            steps: Vec::new(),
        };
        for (from, beside) in [
            (1.5, false),
            (1.75, true),
            (2.25, true),
            (2.5, false),
            (3.0, false),
        ] {
            let work = Work::new("it was", from, 500.0);
            assert_eq!(work.is_beside(&frame), beside, "from {from}");
        }
    }

    #[test]
    fn a_step_most_frames_go_without_usually_takes_nothing() {
        let steps = BTreeMap::from([("rare", vec![9.0, 8.0]), ("often", vec![3.0, 1.0, 2.0])]);
        let usual = middles(steps, 5);
        assert_eq!(usual, BTreeMap::from([("rare", 0.0), ("often", 1.0)]));
    }
}
