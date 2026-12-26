//! Where the time of the game's own thread goes, frame by frame, out of the
//! stamps in front of its calls, and how busy each of the game's threads is.
//! So a drive that is slower than another says itself which step of the
//! frame or which thread made it so (BUG-038).

use std::collections::BTreeMap;

use acevo_core::log::WallClock;
use acevo_hook::frame_steps::Stamp;

/// The files' names and their headers. A step is the call's place in the
/// exe, 0 for the time before the first one, and its microseconds.
pub const STEPS: (&str, &str) = ("acevo_steps.csv", "counter,frame_us,all,steps\n");
pub const THREADS: (&str, &str) = ("acevo_threads.csv", "time,counter,thread,percent,name\n");

/// A step below this many microseconds is left out of a frame's row.
const SHORTEST: f64 = 30.0;

/// The longest steps the summary names.
const NAMED: usize = 12;

/// A thread below this share of a processor is left out.
const LEAST_BUSY: f64 = 0.5;

/// One frame of the game's own thread, from the top of the loop to the next.
#[derive(Clone, Debug)]
pub struct Frame {
    /// The performance counter at its start.
    pub counter: i64,
    /// Its start and its end by the clock of the stamps.
    pub start: u64,
    pub end: u64,
    /// Whether every stamp is there.
    pub all: bool,
    pub stamps: Vec<Stamp>,
}

/// How fast the clock of the stamps goes, measured against the performance
/// counter over all frames so far.
#[derive(Debug, Default)]
pub struct Rate {
    first: Option<(i64, u64)>,
}

impl Rate {
    /// The clock's ticks in a microsecond, once a second has gone by.
    pub fn ticks(&mut self, frame: &Frame, frequency: i64) -> Option<f64> {
        let (counter, at) = *self.first.get_or_insert((frame.counter, frame.start));
        let counts = frame.counter.checked_sub(counter)?;
        if counts < frequency {
            return None;
        }
        let micros = real(u64::try_from(counts).ok()?) * 1e6 / real(u64::try_from(frequency).ok()?);
        Some(real(frame.start.checked_sub(at)?) / micros)
    }
}

/// What a step took over the session, in microseconds.
#[derive(Clone, Copy, Debug, Default)]
struct Total {
    all: f64,
    longest: f64,
}

/// The steps of all frames so far.
#[derive(Debug, Default)]
pub struct Steps {
    totals: BTreeMap<usize, Total>,
    frames: u64,
    took: f64,
    short: u64,
}

impl Steps {
    /// Adds a frame and answers its row. `ticks` are the clock's in a
    /// microsecond, and `place` knows where a call stands.
    pub fn frame(
        &mut self,
        frame: &Frame,
        ticks: f64,
        place: impl Fn(u16) -> Option<usize>,
    ) -> String {
        let mut spent: BTreeMap<usize, u64> = BTreeMap::new();
        let mut add = |place, from: u64, to: u64| {
            *spent.entry(place).or_default() += to.saturating_sub(from);
        };
        let (mut at, mut step) = (frame.start, 0);
        for stamp in &frame.stamps {
            add(step, at, stamp.at);
            (at, step) = (stamp.at, place(stamp.call).unwrap_or(0));
        }
        add(step, at, frame.end);

        let took = real(frame.end.saturating_sub(frame.start)) / ticks;
        self.frames += 1;
        self.took += took;
        self.short += u64::from(!frame.all);
        let mut steps = Vec::new();
        for (place, spent) in spent {
            let micros = real(spent) / ticks;
            let total = self.totals.entry(place).or_default();
            total.all += micros;
            total.longest = total.longest.max(micros);
            if micros >= SHORTEST {
                steps.push(format!("{place:X}:{micros:.0}"));
            }
        }
        format!(
            "{},{took:.0},{},{}\n",
            frame.counter,
            u8::from(frame.all),
            steps.join(" ")
        )
    }

    /// The longest steps by their share of all frames, or nothing where no
    /// frame was followed.
    pub fn summary(&self) -> Option<String> {
        if self.frames == 0 {
            return None;
        }
        let each = |micros: f64| micros / 1e3 / real(self.frames);
        let mut steps: Vec<_> = self.totals.iter().collect();
        steps.sort_by(|a, b| b.1.all.total_cmp(&a.1.all));
        let named: Vec<_> = steps
            .iter()
            .take(NAMED)
            .map(|(place, total)| {
                format!(
                    "{place:X} {:.2} ms and {:.1} at most",
                    each(total.all),
                    total.longest / 1e3
                )
            })
            .collect();
        Some(format!(
            "the game's own thread took {:.2} ms a frame over {} frames, {} of them with steps missing, and its longest steps by their place in the exe are {}",
            each(self.took),
            self.frames,
            self.short,
            named.join(", ")
        ))
    }
}

/// How long each thread had run at the last look, by its number.
#[derive(Debug, Default)]
pub struct Threads {
    last: BTreeMap<u32, [u64; 2]>,
}

impl Threads {
    /// The rows for the threads that ran since the last look, `since`
    /// microseconds ago. Each comes with its number, its name and how long
    /// it has run in the kernel and outside of it, in 100 ns.
    pub fn rows(
        &mut self,
        now: Vec<(u32, String, [u64; 2])>,
        since: f64,
        (at, counter): (WallClock, i64),
    ) -> String {
        let last = std::mem::take(&mut self.last);
        let row = |(id, name, times): (u32, String, [u64; 2])| {
            let now = times.iter().sum::<u64>();
            self.last.insert(id, times);
            let ran = now.saturating_sub(last.get(&id)?.iter().sum::<u64>());
            let percent = real(ran) / 10.0 / since.max(1.0) * 100.0;
            (percent >= LEAST_BUSY).then(|| {
                format!(
                    "{:02}:{:02}:{:02}.{:03},{counter},{id},{percent:.1},{}\n",
                    at.hour,
                    at.minute,
                    at.second,
                    at.millis,
                    name.replace(',', " ")
                )
            })
        };
        now.into_iter().filter_map(row).collect()
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a time stays far below the 2 to the 53 a float holds exactly"
)]
pub(crate) fn real(number: u64) -> f64 {
    number as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(counter: i64, start: u64, end: u64, stamps: &[(u64, u16)]) -> Frame {
        Frame {
            counter,
            start,
            end,
            all: true,
            stamps: stamps
                .iter()
                .map(|(at, call)| Stamp {
                    at: *at,
                    call: *call,
                })
                .collect(),
        }
    }

    fn place(call: u16) -> Option<usize> {
        [0x79_D27E, 0x79_E02D, 0x8F_D691]
            .get(usize::from(call))
            .copied()
    }

    #[test]
    fn the_time_between_two_stamps_is_the_first_one_s() {
        let mut steps = Steps::default();
        // three ticks a microsecond, and the second call is made twice
        let stamps = [(1_300, 0), (4_300, 1), (4_360, 2), (5_260, 1), (8_260, 7)];
        let row = steps.frame(&frame(77, 1_000, 9_001, &stamps), 3.0, place);
        // the call nobody knows counts for the time before the first one
        assert_eq!(row, "77,2667,1,0:347 79D27E:1000 79E02D:1020 8FD691:300\n");
        // what took no 30 microseconds is no part of the row
        let row = steps.frame(&frame(78, 0, 180, &[(89, 0), (178, 1)]), 3.0, place);
        assert_eq!(row, "78,60,1,\n");
        let row = steps.frame(&frame(79, 0, 180, &[(90, 0)]), 3.0, place);
        assert_eq!(row, "79,60,1,0:30 79D27E:30\n");
    }

    #[test]
    fn the_summary_names_the_longest_steps_first() {
        let mut steps = Steps::default();
        assert_eq!(steps.summary(), None);
        steps.frame(&frame(1, 0, 9_000, &[(1_000, 1), (3_000, 0)]), 1.0, place);
        let mut short = frame(2, 0, 5_000, &[(1_000, 1), (3_000, 0)]);
        short.all = false;
        steps.frame(&short, 1.0, place);
        assert_eq!(
            steps.summary().unwrap(),
            "the game's own thread took 7.00 ms a frame over 2 frames, 1 of them with steps missing, and its longest steps by their place in the exe are 79D27E 4.00 ms and 6.0 at most, 79E02D 2.00 ms and 2.0 at most, 0 1.00 ms and 1.0 at most"
        );
    }

    #[test]
    fn a_frame_with_steps_missing_says_so_and_is_counted() {
        let mut steps = Steps::default();
        let whole = frame(1, 0, 90, &[]);
        let mut short = whole.clone();
        short.all = false;
        assert_eq!(steps.frame(&whole, 1.0, place), "1,90,1,0:90\n");
        assert_eq!(steps.frame(&whole, 1.0, place), "1,90,1,0:90\n");
        assert_eq!(steps.frame(&short, 1.0, place), "1,90,0,0:90\n");
        let summary = steps.summary().unwrap();
        assert!(
            summary.contains("over 3 frames, 1 of them with steps missing"),
            "{summary}"
        );
    }

    #[test]
    fn the_clock_s_rate_is_known_after_a_second() {
        let mut rate = Rate::default();
        let at = |counter, start| frame(counter, start, start, &[]);
        assert_eq!(rate.ticks(&at(500, 9_000), 1_000), None);
        assert_eq!(rate.ticks(&at(1_499, 3_300_000_000), 1_000), None);
        let ticks = rate.ticks(&at(1_500, 3_300_009_000), 1_000).unwrap();
        assert!((ticks - 3_300.0).abs() < 1e-6);
        let ticks = rate.ticks(&at(2_500, 6_600_009_000), 1_000).unwrap();
        assert!((ticks - 3_300.0).abs() < 1e-6);
    }

    #[test]
    fn a_thread_has_a_row_once_it_ran_between_two_looks() {
        let mut threads = Threads::default();
        let at = WallClock {
            hour: 9,
            minute: 5,
            second: 7,
            millis: 40,
        };
        let look = |a, b| {
            vec![
                (7, "GameThread".to_owned(), a),
                (9, "Render, Worker 0".to_owned(), b),
            ]
        };
        let first = look([1_000, 0], [0, 0]);
        assert_eq!(threads.rows(first, 1e6, (at, 5)), "");
        // 0.6 s and 0.2 s in the kernel of one, 4.9 ms of the other, over two seconds
        let next = look([2_001_000, 6_000_000], [0, 49_000]);
        assert_eq!(
            threads.rows(next, 2e6, (at, 6)),
            "09:05:07.040,6,7,40.0,GameThread\n"
        );
        let next = look([2_001_000, 6_000_000], [50_000, 49_000]);
        assert_eq!(
            threads.rows(next, 1e6, (at, 7)),
            "09:05:07.040,7,9,0.5,Render  Worker 0\n"
        );
    }
}
