//! Two drives held against each other at the places both went through the same
//! way. Two drives are never alike, and a frame costs what stands around the
//! car, so only the same place on the map can be compared.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

use crate::figures::{Apart, amount, mean, middle, sorted};
use crate::report::apart;
use crate::session::card::Card;
use crate::session::cars::{Drive, Place};
use crate::session::frames::{Frame, step_name};
use crate::session::{Session, SessionError, Span};

/// How many frames a place needs in both drives to count.
const LEAST: usize = 20;

/// How many of the steps that changed the most are named.
const NAMED: usize = 8;

/// A drive, a session's folder and the part of it that counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    pub folder: PathBuf,
    pub span: Span,
}

impl Side {
    /// Reads `FOLDER` or `FOLDER@HH:MM:SS-HH:MM:SS`.
    pub fn parse(text: &str) -> Result<Side, SessionError> {
        // a folder may have an @ of its own, but no colon behind it
        let (folder, span) = match text.rsplit_once('@') {
            Some((folder, span)) if span.contains(':') => (folder, Span::parse(span)?),
            _ => (text, Span::ALL),
        };
        Ok(Side {
            folder: PathBuf::from(folder),
            span,
        })
    }
}

/// What the frames of some moments of a session cost, each a mean in
/// milliseconds but for the frame itself, which is the one in the middle.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Cost {
    pub(crate) frames: usize,
    pub(crate) frame: f64,
    pub(crate) thread: f64,
    pub(crate) card: f64,
    pub(crate) thread_steps: BTreeMap<String, f64>,
    pub(crate) card_steps: BTreeMap<String, f64>,
}

impl Cost {
    /// What these frames cost, by their number in the session.
    pub(crate) fn of(frames: &[(usize, &Frame)], card: &Card) -> Cost {
        let count = amount(frames.len().max(1));
        let mut cost = Cost {
            frames: frames.len(),
            frame: middle(&sorted(frames.iter().map(|(_, frame)| frame.ms))),
            ..Cost::default()
        };
        for (number, frame) in frames {
            cost.thread += (frame.ms - frame.waits()) / count;
            cost.card += card.work(*number) / count;
            for &(place, ms) in &frame.steps {
                *cost.thread_steps.entry(step_name(place)).or_default() += ms / count;
            }
            for (step, ms) in card.frame(*number) {
                let name = card.name(step).to_owned();
                *cost.card_steps.entry(name).or_default() += ms / count;
            }
        }
        cost
    }
}

/// Holds `new` against `old`.
pub fn run(old: &Side, new: &Side, out: &mut dyn Write) -> Result<(), SessionError> {
    let (old, new) = (places(old)?, places(new)?);
    let pairs: Vec<(&Cost, &Cost)> = old
        .iter()
        .filter_map(|(place, old)| Some((old, new.get(place)?)))
        .collect();
    let frames = |side: fn(&(&Cost, &Cost)) -> usize| pairs.iter().map(side).sum::<usize>();
    writeln!(
        out,
        "{} places driven the same way in both, {} frames there in the old drive and {} in the new",
        pairs.len(),
        frames(|(old, _)| old.frames),
        frames(|(_, new)| new.frames)
    )?;
    if pairs.is_empty() {
        return Ok(());
    }
    write_costs(&pairs, ["old", "new"], out)?;
    Ok(())
}

/// Writes how far the second cost of each pair lies from the first, as a
/// whole and step by step.
pub(crate) fn write_costs(
    pairs: &[(&Cost, &Cost)],
    [first, second]: [&str; 2],
    out: &mut dyn Write,
) -> Result<(), SessionError> {
    writeln!(out, "  {:<26}{first:>8}{second:>8}", "ms a frame")?;
    write_figure("the frame in the middle", pairs, |cost| cost.frame, out)?;
    write_figure("the game's thread works", pairs, |cost| cost.thread, out)?;
    write_figure("the graphics card works", pairs, |cost| cost.card, out)?;
    write_steps("the game's thread", pairs, |cost| &cost.thread_steps, out)?;
    write_steps("the graphics card", pairs, |cost| &cost.card_steps, out)
}

fn write_figure(
    name: &str,
    pairs: &[(&Cost, &Cost)],
    figure: fn(&Cost) -> f64,
    out: &mut dyn Write,
) -> Result<(), SessionError> {
    let firsts: Vec<f64> = pairs.iter().map(|(one, _)| figure(one)).collect();
    let seconds: Vec<f64> = pairs.iter().map(|(_, other)| figure(other)).collect();
    let differences: Vec<f64> = firsts.iter().zip(&seconds).map(|(a, b)| b - a).collect();
    if let Some(difference) = Apart::of(&differences) {
        writeln!(
            out,
            "  {name:<26}{:>8.2}{:>8.2}  {}",
            mean(&firsts),
            mean(&seconds),
            apart(&difference)
        )?;
    }
    Ok(())
}

/// The steps that changed the most, by how far their means lie apart.
fn write_steps(
    whose: &str,
    pairs: &[(&Cost, &Cost)],
    steps: fn(&Cost) -> &BTreeMap<String, f64>,
    out: &mut dyn Write,
) -> Result<(), SessionError> {
    let mut names: Vec<&String> = pairs
        .iter()
        .flat_map(|(one, other)| steps(one).keys().chain(steps(other).keys()))
        .collect();
    names.sort_unstable();
    names.dedup();
    let mut changes: Vec<(&String, f64, Apart)> = Vec::new();
    for name in names {
        let ms = |cost: &Cost| steps(cost).get(name).copied().unwrap_or_default();
        let firsts: Vec<f64> = pairs.iter().map(|(one, _)| ms(one)).collect();
        let differences: Vec<f64> = pairs
            .iter()
            .map(|(one, other)| ms(other) - ms(one))
            .collect();
        if let Some(difference) = Apart::of(&differences) {
            changes.push((name, mean(&firsts), difference));
        }
    }
    changes.sort_by(|(_, _, one), (_, _, other)| other.mean.abs().total_cmp(&one.mean.abs()));
    writeln!(out, "steps of {whose} that changed the most")?;
    for (name, first, difference) in changes.into_iter().take(NAMED) {
        writeln!(
            out,
            "      {:>+6.2} give or take {:.2}, from {first:.2}  {name}",
            difference.mean, difference.give_or_take
        )?;
    }
    Ok(())
}

/// What a drive cost at each place it has enough frames of.
fn places(side: &Side) -> Result<BTreeMap<Place, Cost>, SessionError> {
    let session = Session::open(&side.folder)?;
    let frames = session.frames()?;
    let card = session.card(&frames)?;
    let drive = Drive::of(&session.physics()?);
    let mut places: BTreeMap<Place, Vec<(usize, &Frame)>> = BTreeMap::new();
    for (number, frame) in frames.iter().enumerate() {
        if side.span.has(frame.at)
            && let Some(place) = drive.place(frame.at)
        {
            places.entry(place).or_default().push((number, frame));
        }
    }
    places.retain(|_, frames| frames.len() >= LEAST);
    Ok(places
        .into_iter()
        .map(|(place, frames)| (place, Cost::of(&frames, &card)))
        .collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fmt::Write as _;

    use super::*;
    use crate::session::cars::tests::{along, step_bytes};
    use crate::session::tests::{DIAG_CSV, Folder, counter};

    /// A session whose frames each say when they start, in seconds after ten,
    /// how long they and one of the thread's and one of the card's steps
    /// take, in milliseconds. The car stands where `at` says in each second.
    pub(crate) fn session(
        name: &str,
        frames: &[(f64, [f64; 3])],
        at: &[(f64, f64)],
        log: &str,
    ) -> Folder {
        let mut steps = "counter,frame_us,all,steps\n".to_owned();
        let mut lists = "start_counter,end_counter,gpu_ms,queue,step\n".to_owned();
        for &(start, [frame, thread, gpu]) in frames {
            let start = counter(start);
            let [frame, thread] = [frame, thread].map(|ms| (ms * 1000.0).round());
            writeln!(steps, "{start},{frame},1,1F1C285:1000 9D7839:{thread}").unwrap();
            writeln!(lists, "{start},{start},{gpu},q,ground").unwrap();
        }
        let mut physics = Vec::new();
        for &(second, x) in at {
            physics.extend(step_bytes(counter(second), 0.0, 1, Some(along(x, 20.0))));
        }
        Folder::with(
            name,
            &[
                ("acevo_diag.csv", DIAG_CSV.as_bytes()),
                ("acevo_steps.csv", steps.as_bytes()),
                ("gpu_steps.csv", lists.as_bytes()),
                ("acevo_cars.bin", &physics),
                ("acevo_perf.log", log.as_bytes()),
            ],
        )
    }

    /// So many frames alike from a second on.
    pub(crate) fn alike(from: f64, count: u32, ms: [f64; 3]) -> Vec<(f64, [f64; 3])> {
        (0..count)
            .map(|frame| (from + f64::from(frame) * 0.01, ms))
            .collect()
    }

    fn side(folder: &Folder, span: &str) -> Side {
        Side::parse(&format!("{}{span}", folder.0.display())).unwrap()
    }

    #[test]
    fn two_drives_are_compared_only_where_both_have_been() {
        // the first square is 2 ms slower in the new drive, the second 1, and
        // the third has too few frames there
        let mut frames = alike(1.0, 30, [10.0, 3.0, 5.0]);
        frames.extend(alike(2.0, 30, [12.0, 4.0, 6.0]));
        frames.extend(alike(3.0, 30, [99.0, 9.0, 9.0]));
        let places = [(1.5, 0.0), (2.5, 640.0), (3.5, 1280.0)];
        let old = session("compare-old", &frames, &places, "");
        let mut frames = alike(1.0, 25, [12.0, 5.0, 4.9]);
        // just enough of them
        frames.extend(alike(2.0, 20, [13.0, 5.0, 6.5]));
        frames.extend(alike(3.0, 19, [10.0, 3.0, 5.0]));
        let new = session("compare-new", &frames, &places, "");
        let mut out = Vec::new();
        run(&side(&old, ""), &side(&new, ""), &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "\
2 places driven the same way in both, 60 frames there in the old drive and 45 in the new
  ms a frame                     old     new
  the frame in the middle      11.00   12.50  +1.50 give or take 0.50, more in 2 of 2
  the game's thread works      10.00   11.50  +1.50 give or take 0.50, more in 2 of 2
  the graphics card works       5.50    5.70  +0.20 give or take 0.30, more in 1 of 2
steps of the game's thread that changed the most
       +1.50 give or take 0.50, from 3.50  waiting for the ground
       +0.00 give or take 0.00, from 1.00  waiting for the graphics card
steps of the graphics card that changed the most
       +0.20 give or take 0.30, from 5.50  ground
"
        );
    }

    #[test]
    fn a_part_of_a_session_is_a_drive_too() {
        let mut frames = alike(1.0, 30, [10.0, 3.0, 5.0]);
        frames.extend(alike(3.0, 30, [11.0, 3.0, 5.0]));
        let folder = session("compare-parts", &frames, &[(1.5, 0.0), (3.5, 0.0)], "");
        let first = side(&folder, "@10:00:01-10:00:02");
        let second = side(&folder, "@10:00:03-10:00:04");
        let mut out = Vec::new();
        run(&first, &second, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(
            text.contains("in the middle      10.00   11.00  +1.00"),
            "{text}"
        );
        let nowhere = side(&folder, "@10:00:02-10:00:03");
        let mut out = Vec::new();
        run(&first, &nowhere, &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "0 places driven the same way in both, 0 frames there in the old drive and 0 in the new\n"
        );
    }

    #[test]
    fn a_folder_may_have_an_at_sign_of_its_own() {
        let side = Side::parse("logs/me@home").unwrap();
        assert_eq!(side.folder, PathBuf::from("logs/me@home"));
        assert_eq!(side.span, Span::ALL);
        let side = Side::parse("logs/me@home@10:00:00-10:00:01").unwrap();
        assert_eq!(side.folder, PathBuf::from("logs/me@home"));
        assert!(side.span.has(36_000.5));
        assert!(Side::parse("logs/one@10:00:00").is_err());
    }
}
