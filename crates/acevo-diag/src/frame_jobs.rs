//! Lays whole frames out in time, the steps of the game's own thread beside
//! the jobs its helpers ran, so it is seen what a wait was for (BUILD-048).

use acevo_hook::jobs::Job;

use crate::steps::{Frame, real};

/// The file's name and its header. A step is its call's place in the exe, a
/// job its function, each with its start in the frame and its length in
/// microseconds, and a job with the threads it began and ended on.
pub const JOBS: (&str, &str) = ("acevo_jobs.csv", "counter,frame_us,all,steps,jobs\n");

/// One frame in so many is written down.
const EVERY: u32 = 4;

/// Shorter ones are left out, in microseconds.
const SHORTEST: f64 = 20.0;

/// Which frames are written down.
#[derive(Debug, Default)]
pub struct Turns {
    frames: u32,
}

impl Turns {
    /// Whether the next frame is one of them, the first among them.
    pub fn is_next(&mut self) -> bool {
        let own = self.frames.is_multiple_of(EVERY);
        self.frames = self.frames.wrapping_add(1);
        own
    }
}

/// The row of a frame, whose stamps and jobs come with whether all are
/// there. `ticks` are the clock's in a microsecond, `place` knows where a
/// call stands and `name` which function a job runs.
pub fn row(
    frame: &Frame,
    (jobs, all): (&[Job], bool),
    ticks: f64,
    place: impl Fn(u16) -> Option<usize>,
    name: impl Fn(&Job) -> usize,
) -> String {
    let since = |at: u64| {
        // a job may have started in the frame before
        if at >= frame.start {
            real(at - frame.start) / ticks
        } else {
            -real(frame.start - at) / ticks
        }
    };
    let mut steps = Vec::new();
    let ends = frame.stamps.iter().skip(1).map(|next| next.at);
    for (stamp, end) in frame.stamps.iter().zip(ends.chain([frame.end])) {
        let (start, end) = (since(stamp.at), since(end));
        if end - start >= SHORTEST {
            let place = place(stamp.call).unwrap_or(0);
            steps.push(format!("{place:X}@{start:.0}:{:.0}", end - start));
        }
    }
    let mut own: Vec<&Job> = jobs.iter().collect();
    own.sort_by_key(|job| job.start);
    let mut ran = Vec::new();
    for job in own {
        let (start, end) = (since(job.start), since(job.end));
        if end - start >= SHORTEST {
            let [first, last] = job.threads;
            let on = if first == last {
                first.to_string()
            } else {
                format!("{first}>{last}")
            };
            ran.push(format!(
                "{:X}@{start:.0}:{:.0}/{on}",
                name(job),
                end - start
            ));
        }
    }
    format!(
        "{},{:.0},{},{},{}\n",
        frame.counter,
        since(frame.end),
        u8::from(frame.all && all),
        steps.join(" "),
        ran.join(" ")
    )
}

#[cfg(test)]
mod tests {
    use acevo_hook::frame_steps::Stamp;

    use super::*;

    fn job(holds: usize, start: u64, end: u64, threads: [u32; 2]) -> Job {
        Job {
            kind: 0x99_9120,
            holds,
            start,
            end,
            threads,
        }
    }

    fn frame(stamps: &[(u64, u16)]) -> Frame {
        Frame {
            counter: 77,
            start: 1_000,
            end: 41_000,
            all: true,
            stamps: stamps
                .iter()
                .map(|&(at, call)| Stamp { at, call })
                .collect(),
        }
    }

    fn place(call: u16) -> Option<usize> {
        [0x79_E02D, 0x9D_7839].get(usize::from(call)).copied()
    }

    #[test]
    fn a_frame_has_its_steps_and_its_jobs_by_their_start() {
        // two ticks a microsecond
        let stamps = [(1_200, 0), (5_200, 1), (5_238, 0), (40_960, 7)];
        let jobs = [
            job(0x9E_37F0, 3_000, 5_160, [8, 8]),
            // one that began before the frame and ended on another thread
            job(0x12, 600, 1_400, [9, 8]),
            // and one too short to say anything
            job(0x13, 2_000, 2_039, [9, 9]),
            job(0x14, 2_000, 2_040, [9, 9]),
        ];
        let row = row(&frame(&stamps), (&jobs, true), 2.0, place, |job| job.holds);
        assert_eq!(
            row,
            "77,20000,1,79E02D@100:2000 79E02D@2119:17861 0@19980:20,12@-200:400/9>8 14@500:20/9 9E37F0@1000:1080/8\n"
        );
    }

    #[test]
    fn a_frame_with_something_missing_says_so() {
        let whole = frame(&[]);
        let mut short = whole.clone();
        short.all = false;
        let row = |frame, all| row(frame, (&[], all), 2.0, place, |job| job.holds);
        assert_eq!(row(&whole, true), "77,20000,1,,\n");
        assert_eq!(row(&whole, false), "77,20000,0,,\n");
        assert_eq!(row(&short, true), "77,20000,0,,\n");
    }

    #[test]
    fn every_fourth_frame_is_written_down() {
        let mut turns = Turns::default();
        let own: Vec<_> = (0..9).filter(|_| turns.is_next()).collect();
        assert_eq!(own, [0, 4, 8]);
    }
}
