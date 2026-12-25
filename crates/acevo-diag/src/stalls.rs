//! Which frames and which steps of the physics take far longer than those
//! around them, and the lines that say what the game was busy with then
//! (BUG-028).

use std::collections::VecDeque;
use std::sync::Arc;

/// The file's name and its header.
pub const FILE: (&str, &str) = (
    "acevo_stalls.csv",
    "event,kind,start_counter,length_ms,usual_ms,at_ms,thread,calls\n",
);

/// How many beats before one say what is usual, and how many there must be.
const NEIGHBOURS: usize = 31;
const FEWEST: usize = 5;

/// A beat longer than this is a pause or a world that loads, in
/// milliseconds.
const LONGEST: f64 = 1_000.0;

/// How much longer than usual a beat has gone on before others are looked at
/// for it too, in milliseconds.
const OVERDUE: f64 = 4.0;

/// The most looks that are kept, over a second of both threads.
const MOST_LOOKS: usize = 2_600;

/// Something that comes again and again, a frame or a step of the physics.
#[derive(Debug)]
pub struct Beats {
    name: &'static str,
    /// How much longer than usual a long one is, in milliseconds.
    over: f64,
    /// One in so many is kept whatever its length, to hold a long one
    /// against.
    every: u64,
    lengths: VecDeque<f64>,
    seen: u64,
}

/// Why a beat is written down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    pub long: bool,
    /// How long those before it took in the middle, in milliseconds.
    pub usual: f64,
}

impl Beats {
    pub const fn new(name: &'static str, over: f64, every: u64) -> Beats {
        Beats {
            name,
            over,
            every,
            lengths: VecDeque::new(),
            seen: 0,
        }
    }

    /// One is over that took so many milliseconds. Says whether it is
    /// written down.
    pub fn ended(&mut self, length: f64) -> Option<Kept> {
        if !(length > 0.0 && length <= LONGEST) {
            return None;
        }
        let usual = self.usual();
        if self.lengths.len() >= NEIGHBOURS {
            self.lengths.pop_front();
        }
        self.lengths.push_back(length);
        self.seen = self.seen.saturating_add(1);
        let usual = usual?;
        let long = length > usual + self.over;
        (long || self.seen.is_multiple_of(self.every)).then_some(Kept { long, usual })
    }

    /// The middle of the last ones.
    fn usual(&self) -> Option<f64> {
        let mut lengths: Vec<_> = self.lengths.iter().copied().collect();
        lengths.sort_by(f64::total_cmp);
        let middle = lengths.get(lengths.len() / 2).copied();
        middle.filter(|_| lengths.len() >= FEWEST)
    }

    /// Whether one that has gone on for so many milliseconds is late.
    pub fn overdue(&self, gone: f64) -> bool {
        self.usual().is_some_and(|usual| gone > usual + OVERDUE)
    }

    /// What the file calls one of them.
    pub fn kind(&self, kept: Kept) -> String {
        let length = if kept.long { "long" } else { "usual" };
        format!("{length} {}", self.name)
    }
}

/// One look at a thread, by the performance counter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub counter: i64,
    pub thread: Arc<str>,
    /// Where it was, the innermost call first.
    pub calls: Vec<usize>,
}

/// The last looks at the game's threads.
#[derive(Debug, Default)]
pub struct Looks {
    last: VecDeque<Look>,
}

impl Looks {
    pub fn add(&mut self, look: Look) {
        if self.last.len() >= MOST_LOOKS {
            self.last.pop_front();
        }
        self.last.push_back(look);
    }

    /// Those from `start` on and before `end`.
    pub fn between(&self, start: i64, end: i64) -> impl Iterator<Item = &Look> {
        self.last
            .iter()
            .filter(move |look| (start..end).contains(&look.counter))
    }
}

/// A beat that is written down.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub number: u64,
    pub kind: String,
    /// The performance counter as it started.
    pub start: i64,
    /// In milliseconds.
    pub length: f64,
    pub usual: f64,
}

impl Event {
    /// The line for one look, `at` milliseconds into the beat.
    pub fn line(&self, at: f64, thread: &str, calls: &[String]) -> String {
        format!(
            "{},{},{},{:.2},{:.2},{at:.2},{thread},{}\n",
            self.number,
            self.kind,
            self.start,
            self.length,
            self.usual,
            calls.join(" < ")
        )
    }
}

/// An address as the file says it, by the module that holds it.
pub fn named(address: usize, module: Option<(&str, usize)>) -> String {
    match module {
        Some((name, base)) => format!("{name}+{:X}", address.saturating_sub(base)),
        None => format!("{address:X}"),
    }
}

/// A thread as the file names it, by the name the game or Windows gave it
/// and else by its number.
pub fn called(name: Option<&str>, id: u32) -> String {
    match name.filter(|name| !name.is_empty()) {
        // the characters that part a row and its calls stay out of it
        Some(name) => name.replace(|own: char| own.is_control() || ",<".contains(own), " "),
        None => format!("thread {id}"),
    }
}

/// How often others were looked at beside the two threads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Others {
    /// Those who held a lock one of the two waited for.
    pub holders: u64,
    /// The game's workers while a frame was late.
    pub workers: u64,
}

impl Others {
    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        format!(
            "{} more looks at who held a lock one of them waited for, and {} at the game's workers while a frame was late",
            self.holders, self.workers
        )
    }
}

/// The session's totals.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Totals {
    pub looks: u64,
    pub long_frames: u64,
    pub long_steps: u64,
    /// The longest a thread stood still for a look, in microseconds, and all
    /// of them together.
    pub most_held: u128,
    pub held: u128,
}

impl Totals {
    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        let looks = u128::from(self.looks.max(1));
        format!(
            "{} long frames and {} long steps of the physics are written down with what the game was busy with, {} looks at its threads, each of which held one for {} microseconds on average and {} at most",
            self.long_frames,
            self.long_steps,
            self.looks,
            self.held / looks,
            self.most_held
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beats that took 15 ms each, so many of them.
    fn steady(count: usize) -> Beats {
        let mut beats = Beats::new("frame", 8.0, 500);
        for _ in 0..count {
            assert_eq!(beats.ended(15.0), None);
        }
        beats
    }

    #[test]
    fn one_that_takes_over_8_ms_more_than_those_before_it_is_long() {
        for (length, long) in [
            (15.0, false),
            (23.0, false),
            (23.1, true),
            (56.0, true),
            (1_000.0, true),
            // a pause, a world that loads and clocks that say nothing
            (1_000.1, false),
            (0.0, false),
            (-3.0, false),
            (f64::NAN, false),
        ] {
            let kept = Kept {
                long: true,
                usual: 15.0,
            };
            let expected = long.then_some(kept);
            assert_eq!(steady(40).ended(length), expected, "{length}");
        }
    }

    #[test]
    fn the_first_few_have_nothing_to_be_held_against() {
        assert_eq!(steady(4).ended(90.0), None);
        assert!(steady(5).ended(90.0).is_some());
    }

    #[test]
    fn what_is_usual_goes_by_the_middle_of_the_last_31() {
        let mut beats = steady(31);
        // a few long ones do not make long ones usual
        for _ in 0..15 {
            assert_eq!(beats.ended(40.0).map(|kept| kept.usual), Some(15.0));
        }
        // the sixteenth is the middle one of 31
        assert_eq!(beats.ended(40.0).map(|kept| kept.usual), Some(15.0));
        assert_eq!(beats.ended(40.0), None);
        // and one of a pause's length is none of them
        assert_eq!(beats.ended(5_000.0), None);
        assert_eq!(beats.ended(48.1).map(|kept| kept.usual), Some(40.0));
    }

    #[test]
    fn beats_of_no_length_do_not_change_what_is_usual() {
        let mut beats = steady(31);
        for _ in 0..40 {
            assert_eq!(beats.ended(0.0), None);
        }
        assert_eq!(beats.ended(30.0).map(|kept| kept.usual), Some(15.0));
    }

    #[test]
    fn one_in_so_many_is_kept_to_hold_a_long_one_against() {
        let mut beats = Beats::new("step", 5.0, 10);
        let kept: Vec<_> = (1..=30)
            .filter_map(|count| beats.ended(3.0).map(|kept| (count, kept)))
            .collect();
        let usual = Kept {
            long: false,
            usual: 3.0,
        };
        assert_eq!(kept, [(10, usual), (20, usual), (30, usual)]);
        assert_eq!(beats.kind(usual), "usual step");
        let long = Kept {
            long: true,
            ..usual
        };
        assert_eq!(beats.kind(long), "long step");
    }

    #[test]
    fn one_that_goes_on_for_4_ms_longer_than_usual_is_late() {
        for (gone, late) in [(15.0, false), (19.0, false), (19.1, true), (90.0, true)] {
            assert_eq!(steady(31).overdue(gone), late, "{gone}");
        }
        // nothing is usual yet
        assert!(!steady(4).overdue(90.0));
    }

    #[test]
    fn a_thread_goes_by_its_name_and_else_by_its_number() {
        for (name, called_so) in [
            (
                Some("Resource Manager Worker 2"),
                "Resource Manager Worker 2",
            ),
            // a name that would break the row
            (Some("a, b < c\r\n"), "a  b   c  "),
            (Some(""), "thread 4120"),
            (None, "thread 4120"),
        ] {
            assert_eq!(called(name, 4_120), called_so);
        }
    }

    #[test]
    fn the_others_have_a_line_of_their_own() {
        let others = Others {
            holders: 12,
            workers: 340,
        };
        assert_eq!(
            others.summary(),
            "12 more looks at who held a lock one of them waited for, and 340 at the game's workers while a frame was late"
        );
    }

    fn look(counter: i64, thread: &'static str) -> Look {
        Look {
            counter,
            thread: thread.into(),
            calls: vec![7],
        }
    }

    #[test]
    fn a_beat_gets_the_looks_from_its_start_to_the_next_one_s() {
        let mut looks = Looks::default();
        for counter in [90, 100, 110, 199, 200] {
            looks.add(look(counter, "game"));
        }
        looks.add(look(150, "physics"));
        let of_it: Vec<_> = looks
            .between(100, 200)
            .map(|look| (look.counter, &*look.thread))
            .collect();
        assert_eq!(
            of_it,
            [
                (100, "game"),
                (110, "game"),
                (199, "game"),
                (150, "physics")
            ]
        );
    }

    #[test]
    fn the_oldest_looks_make_room() {
        let mut looks = Looks::default();
        for counter in 0..2_605 {
            looks.add(look(counter, "game"));
        }
        assert_eq!(looks.between(0, 5).count(), 0);
        assert_eq!(looks.between(0, 10_000).count(), 2_600);
    }

    #[test]
    fn a_line_says_where_the_thread_was_and_how_it_came_there() {
        let event = Event {
            number: 12,
            kind: "long frame".to_owned(),
            start: 4_124,
            length: 56.913,
            usual: 16.1,
        };
        let game = Some(("AssettoCorsaEVO.exe", 0x7FF6_0000_0000));
        let calls = [
            named(0x7FFA_1234, None),
            named(0x7FF6_0079_D925, game),
            named(0x7FF6_0000_0000, game),
        ];
        assert_eq!(
            event.line(20.04, "game", &calls),
            "12,long frame,4124,56.91,16.10,20.04,game,7FFA1234 < AssettoCorsaEVO.exe+79D925 < AssettoCorsaEVO.exe+0\n"
        );
        assert_eq!(
            FILE.1.trim().split(',').count(),
            event.line(1.0, "game", &[]).split(',').count()
        );
    }

    #[test]
    fn the_summary_says_what_was_found_and_what_looking_cost() {
        let totals = Totals {
            looks: 4,
            long_frames: 3,
            long_steps: 2,
            most_held: 90,
            held: 100,
        };
        assert_eq!(
            totals.summary(),
            "3 long frames and 2 long steps of the physics are written down with what the game was busy with, 4 looks at its threads, each of which held one for 25 microseconds on average and 90 at most"
        );
        // a session without a look
        assert!(Totals::default().summary().ends_with("0 at most"));
    }
}
