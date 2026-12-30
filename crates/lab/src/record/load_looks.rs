//! What the game's threads are busy with while a world loads, the rule for
//! when one does and the rows of its two files. The calls a thread is in the
//! middle of come again and again, so each kind of them is written once and
//! has a number from then on.

use std::collections::HashMap;
use std::ops::Range;

use engine::orders;

/// The files' names and their headers. The calls of a stack are parted by
/// `<`, the innermost first.
pub const LOOKS: (&str, &str) = ("acevo_load_looks.csv", "counter,thread,name,stack\n");
pub const STACKS: (&str, &str) = ("acevo_load_stacks.csv", "stack,calls\n");

/// A frame that has gone on for so long is one of a load, in milliseconds.
/// Those of a pause or a garage are shorter, and one that never ends is a
/// drive that is over, since the menu's own frames are not told.
const LONG: Range<f64> = 300.0..30_000.0;

/// How long after the last sign of a load it may still go on, in
/// milliseconds. In free roam the world and the car come in for some 15 s
/// more behind frames of a usual length.
const AFTER: f64 = 20_000.0;

/// Whether a world loads.
#[derive(Debug, Default)]
pub struct Loading {
    /// When the last frame began, or nought where there was none.
    last: f64,
    until: f64,
}

impl Loading {
    /// Says so at `now`, where the last frame of a world began at `last`,
    /// both in milliseconds, and nought where there was none yet.
    pub fn is_on(&mut self, now: f64, last: f64) -> bool {
        // the first frame of a world, or one behind a long one
        let begins = last - self.last > LONG.start;
        self.last = last;
        if last > 0.0 && (begins || LONG.contains(&(now - last))) {
            self.until = now + AFTER;
        }
        now < self.until
    }
}

/// Whether a thread is one that has a part in a load, by its name. Of the
/// mod's own that is only the one that sends the game's frames.
pub fn has_a_part(name: &str) -> bool {
    if name.starts_with("acevo") {
        return name == orders::THREAD;
    }
    name == "GameThread" || name.starts_with("Physics") || name.contains("Worker")
}

/// Whether the thread at `index` of `count` is looked at in this round, where
/// that goes on all the time. The one of the frames always is, and one of the
/// others by turns.
pub fn has_a_turn(name: &str, index: usize, round: usize, count: usize) -> bool {
    name == "GameThread" || round.checked_rem(count) == Some(index)
}

/// The numbers of the stacks seen so far.
#[derive(Debug, Default)]
pub struct Stacks {
    known: HashMap<Vec<usize>, usize>,
}

impl Stacks {
    /// The number of these calls, and whether they are new.
    pub fn number(&mut self, calls: &[usize]) -> (usize, bool) {
        if let Some(number) = self.known.get(calls) {
            return (*number, false);
        }
        let number = self.known.len();
        self.known.insert(calls.to_vec(), number);
        (number, true)
    }
}

/// The row of one look.
pub fn look(counter: i64, thread: u32, name: &str, stack: usize) -> String {
    format!("{counter},{thread},{name},{stack}\n")
}

/// The row of one stack.
pub fn stack(number: usize, calls: &[String]) -> String {
    format!("{number},{}\n", calls.join("<"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From when to when a load was on, asked every 20 ms as the recorder
    /// does, where a world had frames every 10 ms between these times.
    fn loads(frames: &[(u32, u32)], end: u32) -> Vec<(u32, u32)> {
        let last = |now: u32| {
            let begun = frames.iter().rfind(|(from, _)| *from <= now);
            begun.map_or(0, |&(_, to)| to.min(now / 10 * 10))
        };
        let mut loading = Loading::default();
        let mut loads: Vec<(u32, u32)> = Vec::new();
        for now in (0..end).step_by(20) {
            if !loading.is_on(f64::from(now), f64::from(last(now))) {
                continue;
            }
            match loads.last_mut() {
                Some((_, to)) if *to == now => *to = now + 20,
                _ => loads.push((now, now + 20)),
            }
        }
        loads
    }

    #[test]
    fn a_load_lasts_from_the_first_frame_of_a_world_until_20_s_after_the_last_long_one() {
        // the menu has no frames of a world, one of them goes on for 5 s, and a drive follows
        assert_eq!(
            loads(&[(90_000, 95_000), (100_000, 200_000)], 200_000),
            [(90_000, 120_000)]
        );
        // a garage has a frame of 182 ms and the pause two shorter ones, and each time the menu comes no more follow
        assert_eq!(
            loads(
                &[
                    (90_000, 130_000),
                    (130_180, 135_000),
                    (900_000, 905_000),
                    (905_320, 990_000)
                ],
                990_000
            ),
            [(90_000, 110_000), (135_300, 184_980), (900_000, 925_320)]
        );
        assert_eq!(loads(&[], 500_000), []);
    }

    #[test]
    fn a_long_frame_nobody_saw_go_on_begins_a_load_too() {
        for (gone, on) in [(299.9, false), (300.0, false), (300.1, true)] {
            let mut loading = Loading {
                last: 50_000.0,
                until: 0.0,
            };
            assert_eq!(loading.is_on(50_310.0, 50_000.0 + gone), on, "{gone}");
        }
    }

    #[test]
    fn the_thread_of_the_frames_has_every_turn_and_the_others_one_each() {
        let names = ["Physics Worker 0", "GameThread", "Render Worker 3"];
        let turns = |round| {
            let has = |(index, name): (usize, &&str)| has_a_turn(name, index, round, names.len());
            names.iter().enumerate().map(has).collect::<Vec<_>>()
        };
        assert_eq!(turns(0), [true, true, false]);
        assert_eq!(turns(1), [false, true, false]);
        assert_eq!(turns(2), [false, true, true]);
        assert_eq!(turns(3), turns(0));
        assert!(!has_a_turn("Physics Worker 0", 0, 5, 0));
    }

    #[test]
    fn only_threads_with_a_part_in_a_load_are_looked_at() {
        for name in [
            "GameThread",
            "Physics",
            "Physics Worker 5",
            "Resource Manager Worker 11",
            "Render Worker 0",
            "DirectStorage Worker",
            "acevoperf orders",
        ] {
            assert!(has_a_part(name), "{name}");
        }
        for name in [
            "",
            "FMOD mixer thread",
            "acevo-diag Worker",
            "NotGameThread",
        ] {
            assert!(!has_a_part(name), "{name}");
        }
    }

    #[test]
    fn each_kind_of_calls_has_one_number() {
        let mut stacks = Stacks::default();
        assert_eq!(stacks.number(&[1, 2, 3]), (0, true));
        assert_eq!(stacks.number(&[1, 2]), (1, true));
        assert_eq!(stacks.number(&[1, 2, 3]), (0, false));
        assert_eq!(stacks.number(&[]), (2, true));
        assert_eq!(stacks.number(&[1, 2]), (1, false));
    }

    #[test]
    fn the_rows_have_what_their_headers_say() {
        assert_eq!(
            look(1_234, 56, "Render Worker 0", 7),
            "1234,56,Render Worker 0,7\n"
        );
        let calls = ["a.exe+10", "b.dll+2F", "7FF0"].map(str::to_owned);
        assert_eq!(stack(7, &calls), "7,a.exe+10<b.dll+2F<7FF0\n");
        assert_eq!(stack(8, &calls[..1]), "8,a.exe+10\n");
        assert_eq!(stack(9, &[]), "9,\n");
        for (row, (_, header)) in [(look(1, 2, "x", 3), LOOKS), (stack(1, &calls), STACKS)] {
            assert_eq!(row.matches(',').count(), header.matches(',').count());
        }
    }
}
