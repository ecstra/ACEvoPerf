//! Reads the clock of a frame and the physics' cars, laid out as the game
//! keeps them.

use acevo_sys::game::layout;

use crate::process::{read_counts, read_memory, read_words};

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
    /// The first of them, `layout::CAR_BYTES` each.
    pub first: Vec<u8>,
}

/// The clock at `clock`, just read by the game.
pub(super) fn frame(clock: usize) -> Option<Frame> {
    let [took] = read_counts(clock.checked_add(layout::FRAME_CLOCK_TOOK)?)?;
    Some(Frame {
        now: time(clock, layout::FRAME_CLOCK_NOW)?,
        took: f32::from_bits(took),
    })
}

/// The end of the step the cars are from, in the controller whose lock over
/// them lies at `lock`.
pub(super) fn cars_time(lock: usize) -> Option<f64> {
    let controller = lock.checked_sub(layout::PHYSICS_LOCK)?;
    time(controller, layout::PHYSICS_CARS_TIME)
}

/// The step that just left its cars in the list at `cars` of a controller,
/// with the bytes of the first `most` of them.
pub(super) fn step(cars: usize, most: usize) -> Option<Step> {
    let controller = cars.checked_sub(layout::PHYSICS_CARS)?;
    let [start, end] = read_words(cars)?;
    let bytes = usize::try_from(end.checked_sub(start)?).ok()?;
    let count = bytes / layout::CAR_BYTES;
    if !bytes.is_multiple_of(layout::CAR_BYTES) || count > MOST {
        return None;
    }
    let mut first = vec![0; count.min(most) * layout::CAR_BYTES];
    if !first.is_empty() && !read_memory(usize::try_from(start).ok()?, &mut first) {
        return None;
    }
    Some(Step {
        end: time(controller, layout::PHYSICS_STEP_END)?,
        time: time(controller, layout::PHYSICS_TIME)?,
        cars: count,
        first,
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
            let mut cars = vec![0; firsts.len() * layout::CAR_BYTES];
            for (car, &first) in cars.chunks_mut(layout::CAR_BYTES).zip(firsts) {
                car[0] = first;
                car[layout::CAR_BYTES - 1] = first + 100;
            }
            let mut laid = Laid {
                controller: vec![0; layout::PHYSICS_LOCK + 8],
                cars,
            };
            laid.ends(laid.cars.len());
            laid.put(layout::PHYSICS_CARS_TIME, 9_000.0);
            laid.put(layout::PHYSICS_TIME, 6_003.0);
            laid.put(layout::PHYSICS_STEP_END, 9_003.0);
            laid
        }

        /// The list ends `bytes` behind its start.
        fn ends(&mut self, bytes: usize) {
            let start = self.cars.as_ptr().addr();
            for (at, end) in [(0, start), (8, start.wrapping_add(bytes))] {
                let at = layout::PHYSICS_CARS + at;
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
        let mut clock = [0_u8; layout::FRAME_CLOCK_TOOK + 4];
        clock[layout::FRAME_CLOCK_NOW..][..8].copy_from_slice(&81_234.5_f64.to_le_bytes());
        clock[layout::FRAME_CLOCK_TOOK..][..4].copy_from_slice(&0.0135_f32.to_le_bytes());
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
        assert_eq!(cars_time(laid.at(layout::PHYSICS_LOCK)), Some(9_000.0));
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
            let left = step(laid.at(layout::PHYSICS_CARS), most).unwrap();
            assert_eq!(left.end, 9_003.0);
            assert_eq!(left.time, 6_003.0);
            assert_eq!(left.cars, firsts.len());
            assert_eq!(left.first, laid.cars[..kept * layout::CAR_BYTES]);
        }
    }

    #[test]
    fn a_list_that_is_none_is_no_step() {
        let mut laid = Laid::new(&[1, 2]);
        let cars = laid.at(layout::PHYSICS_CARS);
        // an end before the start, and inside a car
        for end in [0_usize.wrapping_sub(layout::CAR_BYTES), 100] {
            laid.ends(end);
            assert_eq!(step(cars, 2), None);
        }
        // the most cars, of which none is read, and one more
        for (count, read) in [(MOST, true), (MOST + 1, false)] {
            laid.ends(count * layout::CAR_BYTES);
            assert_eq!(step(cars, 0).is_some(), read, "{count} cars");
        }
        assert_eq!(step(0, 2), None);
    }
}
