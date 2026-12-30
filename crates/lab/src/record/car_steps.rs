//! Puts each frame's clock beside the step of the physics it shows, for
//! `acevo_clocks.csv`, and lays out the cars of each step, for
//! `acevo_cars.bin`, and what a server sends of its traffic, for
//! `acevo_server_traffic.csv`.

use crate::hook::physics_steps::{Frame, Step};
use crate::hook::server_traffic::Packet;

pub const CLOCKS: (&str, &str) = (
    "acevo_clocks.csv",
    "frame_counter,frame_ms,took_s,taken_counter,step_end_ms\n",
);
pub const CARS: &str = "acevo_cars.bin";
pub const OTHER_CARS: &str = "acevo_other_cars.bin";
pub const SERVER_TRAFFIC: (&str, &str) = (
    "acevo_server_traffic.csv",
    "counter,arrived_ms,sent_ms,car,x,y,z,speed_x,speed_y,speed_z\n",
);

/// The most bytes of cars written into both files together, more than an hour
/// with one car and some 25 minutes with a hundred.
pub const MOST_BYTES: u64 = 1 << 32;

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

/// The bytes of the cars of a step that are kept in short, its counter and
/// how many bytes of them follow, then those. A step without any has none.
pub fn other_bytes(counter: i64, step: &Step) -> Vec<u8> {
    if step.others.is_empty() {
        return Vec::new();
    }
    let len = u32::try_from(step.others.len()).unwrap_or(u32::MAX);
    let mut bytes = Vec::new();
    bytes.extend(counter.to_le_bytes());
    bytes.extend(len.to_le_bytes());
    bytes.extend(&step.others);
    bytes
}

/// The line of a packet of a server's traffic.
pub fn traffic_row(counter: i64, packet: &Packet) -> String {
    let Packet {
        arrived,
        sent,
        number,
        place: [x, y, z],
        speed: [speed_x, speed_y, speed_z],
    } = packet;
    format!(
        "{counter},{arrived:.3},{sent:.3},{number},{x:.3},{y:.3},{z:.3},{speed_x:.3},{speed_y:.3},{speed_z:.3}\n"
    )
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
    /// The most cars the physics had in one step.
    pub most_cars: usize,
}

impl Totals {
    pub fn summary(&self) -> String {
        let Totals {
            frames,
            steps,
            left_out,
            most_cars,
        } = self;
        let mut line = format!("{frames} frames took their cars from {steps} steps of the physics");
        if *most_cars > 1 {
            line = format!("{line}, with up to {most_cars} cars in one");
        }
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
            others: vec![1],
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
            most_cars: 1,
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
        let online = Totals {
            most_cars: 2,
            ..totals
        };
        assert_eq!(
            online.summary(),
            "9000 frames took their cars from 40000 steps of the physics, with up to 2 cars in one"
        );
    }

    #[test]
    fn a_packet_of_the_traffic_is_a_line_with_both_clocks() {
        let packet = Packet {
            arrived: 9_003.0,
            sent: 812_345.5,
            number: 41,
            place: [3_510.5, 611.0, -4_900.25],
            speed: [22.25, 0.0, -1.5],
        };
        let row = traffic_row(1_234, &packet);
        assert_eq!(
            row,
            "1234,9003.000,812345.500,41,3510.500,611.000,-4900.250,22.250,0.000,-1.500\n"
        );
        let columns = SERVER_TRAFFIC.1.split(',').count();
        assert_eq!(row.split(',').count(), columns);
    }

    #[test]
    fn the_other_cars_of_a_step_stand_behind_its_counter() {
        let mut step = Step {
            end: 9_003.0,
            time: 6_003.0,
            cars: 3,
            first: vec![7],
            others: vec![4, 5, 6],
        };
        let mut bytes = Vec::new();
        bytes.extend(1_234_i64.to_le_bytes());
        bytes.extend(3_u32.to_le_bytes());
        bytes.extend([4, 5, 6]);
        assert_eq!(other_bytes(1_234, &step), bytes);
        step.others.clear();
        assert_eq!(other_bytes(1_234, &step), Vec::<u8>::new());
    }
}
