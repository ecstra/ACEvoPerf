//! What the fix under test does, from the turns of one drive. The seconds next
//! to each other go through nearly the same, so each turn is held against the
//! mean of the two beside it.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use crate::compare::{Cost, write_costs};
use crate::figures::Speed;
use crate::report::line;
use crate::session::frames::Frame;
use crate::session::{Clock, Session, SessionError, Span};

/// The first half second of a turn still has work of the one before.
const SETTLES: f64 = 0.5;

/// How many frames a turn needs to count.
const LEAST: usize = 30;

/// One turn, with the fix or without it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    with: bool,
    span: Span,
}

pub fn run(folder: &Path, out: &mut dyn Write) -> Result<(), SessionError> {
    let session = Session::open(folder)?;
    let turns = read_turns(&session.log()?, &session.clock);
    if turns.is_empty() {
        writeln!(
            out,
            "the mod's log has no turns of a fix under test, which Ctrl+Shift+F6 starts in a drive"
        )?;
        return Ok(());
    }
    let frames = session.frames()?;
    let card = session.card(&frames)?;
    let numbered: Vec<(usize, &Frame)> = frames.iter().enumerate().collect();
    let of_turn = |turn: &Turn| -> Vec<(usize, &Frame)> {
        let inside = |frame: &Frame| turn.span.has(frame.at);
        numbered
            .iter()
            .filter(|(_, frame)| inside(frame))
            .copied()
            .collect()
    };
    let costs: Vec<Cost> = turns
        .iter()
        .map(|turn| Cost::of(&of_turn(turn), &card))
        .collect();
    let mut pairs = Vec::new();
    let mut threes = turns.windows(3).zip(costs.windows(3));
    while let Some(([before, turn, after], [cost_before, cost, cost_after])) = threes.next() {
        let one_by_one = before.with != turn.with && after.with != turn.with;
        let enough = [cost_before, cost, cost_after]
            .iter()
            .all(|cost| cost.frames >= LEAST);
        if one_by_one && enough {
            let beside = between(cost_before, cost_after);
            pairs.push(if turn.with {
                (beside, cost.clone())
            } else {
                (cost.clone(), beside)
            });
        }
    }
    writeln!(
        out,
        "{} turns, {} of them held against the two beside them",
        turns.len(),
        pairs.len()
    )?;
    for (with, name) in [(false, "without the fix"), (true, "with the fix")] {
        let of_kind = turns.iter().filter(|turn| turn.with == with);
        let ms = of_kind.flat_map(of_turn).map(|(_, frame)| frame.ms);
        if let Some(speed) = Speed::of(ms) {
            line(
                out,
                name,
                &format!(
                    "{:.1} frames a second in the middle, {:.1} on average, {:.1} over the slowest hundredth",
                    speed.middle, speed.average, speed.low
                ),
            )?;
        }
    }
    let pairs: Vec<(&Cost, &Cost)> = pairs.iter().map(|(one, other)| (one, other)).collect();
    if pairs.is_empty() {
        return Ok(());
    }
    write_costs(&pairs, ["without", "with"], out)
}

/// The turns the mod's log names. The last line of them ends the turns, and
/// one that says the fix waits ends a turn early.
fn read_turns(log: &str, clock: &Clock) -> Vec<Turn> {
    let mut turns = Vec::new();
    let mut open: Option<(bool, f64)> = None;
    for line in log.lines() {
        let Some((_, says)) = line.split_once("the fix under test ") else {
            continue;
        };
        let Some((what, counter)) = says.split_once(" at ") else {
            continue;
        };
        let Ok(counter) = counter.trim().parse() else {
            continue;
        };
        let at = clock.seconds(counter);
        if let Some((with, from)) = open.take() {
            let span = Span {
                from: from + SETTLES,
                to: at,
            };
            turns.push(Turn { with, span });
        }
        open = match what {
            "is on" => Some((true, at)),
            "is off" => Some((false, at)),
            _ => None,
        };
    }
    turns
}

/// What lies halfway between two costs.
fn between(one: &Cost, other: &Cost) -> Cost {
    let half = |one: f64, other: f64| f64::midpoint(one, other);
    let steps = |one: &BTreeMap<String, f64>, other: &BTreeMap<String, f64>| {
        let mut steps: BTreeMap<String, f64> = BTreeMap::new();
        for (name, ms) in one.iter().chain(other) {
            *steps.entry(name.clone()).or_default() += ms / 2.0;
        }
        steps
    };
    Cost {
        frames: one.frames.saturating_add(other.frames),
        frame: half(one.frame, other.frame),
        thread: half(one.thread, other.thread),
        card: half(one.card, other.card),
        thread_steps: steps(&one.thread_steps, &other.thread_steps),
        card_steps: steps(&one.card_steps, &other.card_steps),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::tests::{alike, session};
    use crate::session::tests::{clock, counter};

    /// The mod's log with these words at these seconds after ten.
    fn log(turns: &[(&str, f64)]) -> String {
        let mut log = "[10:00:00.000] info [mod] the first line\n".to_owned();
        for (what, at) in turns {
            let line = format!(
                "info [bench] the fix under test {what} at {}\n",
                counter(*at)
            );
            log.push_str(&line);
        }
        log
    }

    #[test]
    fn a_turn_starts_half_a_second_in_and_ends_as_the_next_begins() {
        let log = log(&[
            ("is off", 1.0),
            ("is on", 5.0),
            ("waits", 8.0),
            ("is off", 20.0),
            ("is on", 24.0),
        ]);
        let turns = read_turns(&log, &clock());
        let expected = [(false, 1.5, 5.0), (true, 5.5, 8.0), (false, 20.5, 24.0)];
        assert_eq!(turns.len(), 3);
        for (turn, (with, from, to)) in turns.iter().zip(expected) {
            assert_eq!(turn.with, with);
            assert!((turn.span.from - 36_000.0 - from).abs() < 1e-6, "{turn:?}");
            assert!((turn.span.to - 36_000.0 - to).abs() < 1e-6, "{turn:?}");
        }
        assert_eq!(read_turns("the fix under test is on at x\n", &clock()), []);
    }

    #[test]
    fn each_turn_is_held_against_the_two_beside_it() {
        // the drive gets slower by a millisecond a turn and the fix takes one off
        let turns = [
            ("is off", 1.0),
            ("is on", 2.0),
            ("is off", 3.0),
            ("is on", 4.0),
        ];
        let mut frames = alike(1.6, 35, [10.0, 3.0, 6.0]);
        // the first half second of a turn does not count
        frames.extend(alike(2.0, 40, [90.0, 3.0, 9.0]));
        frames.extend(alike(2.6, 35, [10.0, 2.0, 5.0]));
        frames.extend(alike(3.6, 35, [12.0, 3.0, 6.0]));
        let folder = session("turns", &frames, &[], &log(&turns));
        let mut out = Vec::new();
        run(&folder.0, &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "\
3 turns, 1 of them held against the two beside them
  without the fix         83.3 frames a second in the middle, 90.9 on average, 83.3 over the slowest hundredth
  with the fix            100.0 frames a second in the middle, 100.0 on average, 100.0 over the slowest hundredth
  ms a frame                 without    with
  the frame in the middle      11.00   10.00  -1.00 give or take 0.00, more in 0 of 1
  the game's thread works      10.00    9.00  -1.00 give or take 0.00, more in 0 of 1
  the graphics card works       6.00    5.00  -1.00 give or take 0.00, more in 0 of 1
steps of the game's thread that changed the most
       -1.00 give or take 0.00, from 3.00  waiting for the ground
       +0.00 give or take 0.00, from 1.00  waiting for the graphics card
steps of the graphics card that changed the most
       -1.00 give or take 0.00, from 6.00  ground
"
        );
    }

    #[test]
    fn a_turn_without_the_fix_counts_the_other_way_round() {
        let turns = [
            ("is on", 1.0),
            ("is off", 2.0),
            ("is on", 3.0),
            ("is off", 4.0),
        ];
        let mut frames = alike(1.6, 35, [10.0, 3.0, 5.0]);
        frames.extend(alike(2.6, 35, [13.0, 3.0, 5.0]));
        // too few to count
        frames.extend(alike(3.6, 29, [11.0, 3.0, 5.0]));
        let text = |frames: &[(f64, [f64; 3])], name| {
            let folder = session(name, frames, &[], &log(&turns));
            let mut out = Vec::new();
            run(&folder.0, &mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        let few = text(&frames, "turns-few");
        assert!(few.starts_with("3 turns, 0 of them held"), "{few}");
        assert!(few.ends_with("over the slowest hundredth\n"), "{few}");
        frames.extend(alike(3.9, 1, [11.0, 3.0, 5.0]));
        let whole = text(&frames, "turns-off");
        assert!(
            whole.contains("in the middle      13.00   10.50  -2.50"),
            "{whole}"
        );
    }

    #[test]
    fn a_turn_beside_one_of_its_own_kind_is_held_against_none() {
        // the replay stood for its pictures, and the fix came on again behind them
        let turns = [
            ("is off", 1.0),
            ("is on", 2.0),
            ("waits", 3.0),
            ("is on", 3.0),
            ("is off", 4.0),
        ];
        let mut frames = alike(1.6, 35, [10.0, 3.0, 5.0]);
        frames.extend(alike(2.6, 35, [10.0, 3.0, 5.0]));
        frames.extend(alike(3.6, 35, [10.0, 3.0, 5.0]));
        let folder = session("turns-twice", &frames, &[], &log(&turns));
        let mut out = Vec::new();
        run(&folder.0, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("3 turns, 0 of them held"), "{text}");
    }

    #[test]
    fn a_drive_without_turns_says_how_to_start_them() {
        let folder = session("turns-none", &[], &[], "nothing\n");
        let mut out = Vec::new();
        run(&folder.0, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("Ctrl+Shift+F6"), "{text}");
    }
}
