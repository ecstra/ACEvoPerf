//! Puts each frame's clock beside the step of the physics it shows, for
//! `acevo_clocks.csv`, and lays out the cars of each step, for
//! `acevo_cars.bin` (BUG-028).

use acevo_hook::physics_steps::{Frame, Step};

pub const CLOCKS: (&str, &str) = (
    "acevo_clocks.csv",
    "frame_counter,frame_ms,took_s,taken_counter,step_end_ms\n",
);
pub const CARS: &str = "acevo_cars.bin";

/// The most bytes of cars written, some nine minutes with two cars.
pub const MOST_BYTES: u64 = 1 << 30;

/// The top of a frame that has not taken its cars yet.
#[derive(Debug, Default)]
pub struct Clocks {
    frame: Option<(i64, Frame)>,
}

impl Clocks {
    /// A frame starts.
    pub fn frame(&mut self, counter: i64, frame: Frame) {
        self.frame = Some((counter, frame));
    }

    /// Cars are taken from the step that ends at `end`. Gives the frame's
    /// line, and none where it took some before or none has started.
    pub fn taken(&mut self, counter: i64, end: f64) -> Option<String> {
        let (started, Frame { now, took }) = self.frame.take()?;
        Some(format!("{started},{now:.4},{took:.6},{counter},{end:.4}\n"))
    }
}

/// The bytes of a step, its counter, its end, the physics' time, how many
/// cars there are and how many bytes of them follow, then those.
pub fn step_bytes(counter: i64, step: &Step) -> Vec<u8> {
    let count = |number: usize| u32::try_from(number).unwrap_or(u32::MAX).to_le_bytes();
    let mut bytes = Vec::new();
    bytes.extend(counter.to_le_bytes());
    bytes.extend(step.end.to_le_bytes());
    bytes.extend(step.time.to_le_bytes());
    bytes.extend(count(step.cars));
    bytes.extend(count(step.first.len()));
    bytes.extend(&step.first);
    bytes
}

/// Whether `more` bytes still fit behind the ones `written`.
pub fn fits(written: u64, more: usize) -> bool {
    u64::try_from(more)
        .ok()
        .and_then(|more| written.checked_add(more))
        .is_some_and(|bytes| bytes <= MOST_BYTES)
}

/// What the session's summary says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub frames: u64,
    pub steps: u64,
    /// Steps whose cars found no room.
    pub left_out: u64,
}

impl Totals {
    pub fn summary(&self) -> String {
        let Totals {
            frames,
            steps,
            left_out,
        } = self;
        let line = format!("{frames} frames took their cars from {steps} steps of the physics");
        if *left_out > 0 {
            format!("{line}, and the cars of {left_out} steps found no room in their file")
        } else {
            line
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Frame = Frame {
        now: 81_234.5,
        took: 0.0135,
    };

    #[test]
    fn a_frame_s_line_has_its_clock_and_the_step_it_shows() {
        let mut clocks = Clocks::default();
        clocks.frame(1_000, FRAME);
        let line = clocks.taken(1_400, 81_236.0).unwrap();
        assert_eq!(line, "1000,81234.5000,0.013500,1400,81236.0000\n");
        assert_eq!(line.split(',').count(), CLOCKS.1.split(',').count());
    }

    #[test]
    fn a_frame_gets_one_line_and_only_once_it_has_started() {
        let mut clocks = Clocks::default();
        assert_eq!(clocks.taken(900, 81_233.0), None);
        // a frame that took no cars gives way to the next
        clocks.frame(1_000, FRAME);
        clocks.frame(2_000, FRAME);
        let line = clocks.taken(2_400, 81_250.0).unwrap();
        assert!(line.starts_with("2000,"));
        assert_eq!(clocks.taken(2_500, 81_253.0), None);
    }

    #[test]
    fn a_step_is_laid_out_with_its_cars_behind_it() {
        let step = Step {
            end: 9_003.0,
            time: 6_003.0,
            cars: 21,
            first: vec![7, 8, 9],
        };
        let mut bytes = Vec::new();
        bytes.extend(1_234_i64.to_le_bytes());
        bytes.extend(9_003.0_f64.to_le_bytes());
        bytes.extend(6_003.0_f64.to_le_bytes());
        bytes.extend(21_u32.to_le_bytes());
        bytes.extend(3_u32.to_le_bytes());
        bytes.extend([7, 8, 9]);
        assert_eq!(step_bytes(1_234, &step), bytes);
    }

    #[test]
    fn cars_are_written_until_the_file_is_full() {
        for (written, more, fit) in [
            (0, 32, true),
            (MOST_BYTES - 32, 32, true),
            (MOST_BYTES - 31, 32, false),
            (MOST_BYTES, 0, true),
            (u64::MAX, 32, false),
        ] {
            assert_eq!(fits(written, more), fit, "{more} behind {written}");
        }
    }

    #[test]
    fn the_summary_counts_the_frames_and_steps() {
        let totals = Totals {
            frames: 9_000,
            steps: 40_000,
            left_out: 0,
        };
        assert_eq!(
            totals.summary(),
            "9000 frames took their cars from 40000 steps of the physics"
        );
        let full = Totals {
            left_out: 12,
            ..totals
        };
        assert_eq!(
            full.summary(),
            "9000 frames took their cars from 40000 steps of the physics, and the cars of 12 steps found no room in their file"
        );
    }
}
