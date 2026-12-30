//! Reads the clock of a frame and the physics' cars, laid out as the game
//! keeps them.

use std::ops::Range;

use engine::process::{read_counts, read_memory, read_words};
use physics::interpolation::places::{
    CAR_BYTES, CAR_MATRICES, CAR_SPEED, CAR_TURNING, FRAME_CLOCK_TOOK, PHYSICS_CARS_TIME,
    PHYSICS_TIME,
};
use physics::shared::PHYSICS_STEP_END;

use super::places::{FRAME_CLOCK_NOW, PHYSICS_CARS, PHYSICS_LOCK};

/// The most cars a step is read for, far above what the game has.
const MOST: usize = 1_024;

/// The top of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The game's clock, in milliseconds.
    pub now: f64,
    /// How long the frame before took, in seconds, as the game goes by it.
    pub took: f32,
}

/// What a step of the physics leaves.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// When it ends, on the clock of `Frame::now`.
    pub end: f64,
    /// The physics' own time, in milliseconds.
    pub time: f64,
    /// How many cars it left.
    pub cars: usize,
    /// The first of them, `CAR_BYTES` each.
    pub first: Vec<u8>,
    /// The ones behind those, `Other::BYTES` each.
    pub others: Vec<u8>,
}

/// What is kept of a car behind the first ones, all the mod moves it by.
struct Other;

impl Other {
    /// The third axis of its body, which ends in a number of no use, its
    /// place, its speed and its turning, by their bytes in the car.
    const PARTS: [Range<usize>; 3] = [
        CAR_MATRICES + 32..CAR_MATRICES + 60,
        CAR_SPEED..CAR_SPEED + 12,
        CAR_TURNING..CAR_TURNING + 12,
    ];
    const FIRST: usize = CAR_MATRICES + 32;

    const BYTES: usize = 52;

    /// The most of them kept of a step, more than any server lets in.
    const MOST: usize = 512;

    /// What is kept of the car at `car`.
    fn read(car: usize) -> Option<Vec<u8>> {
        // one reading for all of it, since each is a call into Windows
        let mut read = [0; CAR_TURNING + 12 - Self::FIRST];
        if !read_memory(car.checked_add(Self::FIRST)?, &mut read) {
            return None;
        }
        let mut kept = Vec::with_capacity(Self::BYTES);
        for Range { start, end } in Self::PARTS {
            let part = start.checked_sub(Self::FIRST)?..end.checked_sub(Self::FIRST)?;
            kept.extend(read.get(part)?);
        }
        Some(kept)
    }
}

/// The clock at `clock`, just read by the game.
pub(super) fn frame(clock: usize) -> Option<Frame> {
    let [took] = read_counts(clock.checked_add(FRAME_CLOCK_TOOK)?)?;
    Some(Frame {
        now: time(clock, FRAME_CLOCK_NOW)?,
        took: f32::from_bits(took),
    })
}

/// The end of the step the cars are from, in the controller whose lock over
/// them lies at `lock`.
pub(super) fn cars_time(lock: usize) -> Option<f64> {
    let controller = lock.checked_sub(PHYSICS_LOCK)?;
    time(controller, PHYSICS_CARS_TIME)
}

/// The step that just left its cars in the list at `cars` of a controller,
/// with the bytes of the first `most` of them.
pub(super) fn step(cars: usize, most: usize) -> Option<Step> {
    let controller = cars.checked_sub(PHYSICS_CARS)?;
    let [start, end] = read_words(cars)?;
    let bytes = usize::try_from(end.checked_sub(start)?).ok()?;
    let count = bytes / CAR_BYTES;
    if !bytes.is_multiple_of(CAR_BYTES) || count > MOST {
        return None;
    }
    let start = usize::try_from(start).ok()?;
    let mut first = vec![0; count.min(most) * CAR_BYTES];
    if !first.is_empty() && !read_memory(start, &mut first) {
        return None;
    }
    // the step counts without them, up to the first that cannot be read
    let others = (most..count)
        .take(Other::MOST)
        .map_while(|car| Other::read(start.checked_add(car * CAR_BYTES)?))
        .flatten()
        .collect();
    Some(Step {
        end: time(controller, PHYSICS_STEP_END)?,
        time: time(controller, PHYSICS_TIME)?,
        cars: count,
        first,
        others,
    })
}

/// One of the game's times, `at` bytes into the object at `object`.
fn time(object: usize, at: usize) -> Option<f64> {
    let [bits] = read_words(object.checked_add(at)?)?;
    Some(f64::from_bits(bits))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A controller laid out as the game's, with cars of these first bytes.
    struct Laid {
        controller: Vec<u8>,
        cars: Vec<u8>,
    }

    impl Laid {
        fn new(firsts: &[u8]) -> Laid {
            let mut cars = vec![0; firsts.len() * CAR_BYTES];
            for (car, &first) in cars.chunks_mut(CAR_BYTES).zip(firsts) {
                car[0] = first;
                car[CAR_BYTES - 1] = first + 100;
            }
            let mut laid = Laid {
                controller: vec![0; PHYSICS_LOCK + 8],
                cars,
            };
            laid.ends(laid.cars.len());
            laid.put(PHYSICS_CARS_TIME, 9_000.0);
            laid.put(PHYSICS_TIME, 6_003.0);
            laid.put(PHYSICS_STEP_END, 9_003.0);
            laid
        }

        /// The list ends `bytes` behind its start.
        fn ends(&mut self, bytes: usize) {
            let start = self.cars.as_ptr().addr();
            for (at, end) in [(0, start), (8, start.wrapping_add(bytes))] {
                let at = PHYSICS_CARS + at;
                self.controller[at..at + 8].copy_from_slice(&end.to_le_bytes());
            }
        }

        fn put(&mut self, at: usize, time: f64) {
            self.controller[at..at + 8].copy_from_slice(&time.to_le_bytes());
        }

        fn at(&self, at: usize) -> usize {
            self.controller.as_ptr().addr() + at
        }
    }

    #[test]
    fn the_clock_says_when_it_is_and_how_long_the_last_frame_took() {
        let mut clock = [0_u8; FRAME_CLOCK_TOOK + 4];
        clock[FRAME_CLOCK_NOW..][..8].copy_from_slice(&81_234.5_f64.to_le_bytes());
        clock[FRAME_CLOCK_TOOK..][..4].copy_from_slice(&0.0135_f32.to_le_bytes());
        let read = Frame {
            now: 81_234.5,
            took: 0.0135,
        };
        assert_eq!(frame(clock.as_ptr().addr()), Some(read));
        assert_eq!(frame(0), None);
        assert_eq!(frame(usize::MAX), None);
    }

    #[test]
    fn the_cars_time_is_found_from_the_lock_over_them() {
        let laid = Laid::new(&[1]);
        assert_eq!(cars_time(laid.at(PHYSICS_LOCK)), Some(9_000.0));
        assert_eq!(cars_time(0), None);
    }

    #[test]
    fn a_step_comes_with_its_own_end_and_the_first_cars() {
        for (firsts, most, kept) in [
            (&[1, 2, 3][..], 2, 2),
            (&[1, 2, 3], 3, 3),
            (&[1], 2, 1),
            (&[1, 2], 0, 0),
            (&[], 2, 0),
        ] {
            let laid = Laid::new(firsts);
            let left = step(laid.at(PHYSICS_CARS), most).unwrap();
            assert_eq!(left.end, 9_003.0);
            assert_eq!(left.time, 6_003.0);
            assert_eq!(left.cars, firsts.len());
            assert_eq!(left.first, laid.cars[..kept * CAR_BYTES]);
        }
    }

    #[test]
    fn the_cars_behind_the_first_ones_are_kept_in_short() {
        let mut laid = Laid::new(&[1, 2, 3]);
        for (car, bytes) in (0_u8..).zip(laid.cars.chunks_mut(CAR_BYTES)) {
            // the axis with its spare number and the place, the speed, and
            // the turning, each byte told apart from its neighbours'
            for (part, (from, len)) in (0_u8..).zip([(0x34, 28), (0x2C8, 12), (0x2F8, 12)]) {
                for (at, byte) in (0_u8..).zip(&mut bytes[from..from + len]) {
                    *byte = 50 * (car + 1) + 28 * part + at;
                }
            }
        }
        let kept = |car: u8| -> Vec<u8> {
            let base = 50 * (car + 1);
            let parts = [(0, 28), (28, 12), (56, 12)];
            parts
                .into_iter()
                .flat_map(|(from, len)| (0..len).map(move |at| base + from + at))
                .collect()
        };
        for (most, others) in [
            (0, [kept(0), kept(1), kept(2)].concat()),
            (1, [kept(1), kept(2)].concat()),
            (2, kept(2)),
            (3, Vec::new()),
            (4, Vec::new()),
        ] {
            let left = step(laid.at(PHYSICS_CARS), most).unwrap();
            assert_eq!(left.others.len() % Other::BYTES, 0);
            assert_eq!(left.others, others, "behind {most}");
        }
    }

    #[test]
    fn no_more_than_the_most_others_are_kept() {
        let laid = Laid::new(&[0; Other::MOST + 2]);
        let left = step(laid.at(PHYSICS_CARS), 1).unwrap();
        assert_eq!(left.cars, Other::MOST + 2);
        assert_eq!(left.others.len(), Other::MOST * Other::BYTES);
    }

    #[test]
    fn a_list_that_is_none_is_no_step() {
        let mut laid = Laid::new(&[1, 2]);
        let cars = laid.at(PHYSICS_CARS);
        // an end before the start, and inside a car
        for end in [0_usize.wrapping_sub(CAR_BYTES), 100] {
            laid.ends(end);
            assert_eq!(step(cars, 2), None);
        }
        // the most cars, of which none is read, and one more
        for (count, read) in [(MOST, true), (MOST + 1, false)] {
            laid.ends(count * CAR_BYTES);
            assert_eq!(step(cars, 0).is_some(), read, "{count} cars");
        }
        assert_eq!(step(0, 2), None);
    }
}
