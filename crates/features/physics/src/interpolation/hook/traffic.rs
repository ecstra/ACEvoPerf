//! A server's traffic as the physics hands it to a frame, moved on where it
//! lies.

use std::{ptr, slice};

use engine::process::read_words;

use crate::shared::{SERVER_CAR_BYTES, SERVER_CAR_PLACE, SERVER_CAR_SPEED};

/// The most cars a list is read for, far above what a server sends.
const MOST: usize = 1_024;

/// Moves each car of the list at `list` by so many seconds at its own speed.
/// Nothing where that does not read as a list of them.
///
/// # Safety
///
/// The game has just filled the list, and nobody else reads or writes its
/// cars before this returns.
pub(super) unsafe fn move_all(list: usize, seconds: f32) -> Option<()> {
    let [start, end] = read_words(list)?;
    let bytes = usize::try_from(end.checked_sub(start)?).ok()?;
    let start = usize::try_from(start).ok()?;
    if bytes == 0 || !bytes.is_multiple_of(SERVER_CAR_BYTES) || bytes / SERVER_CAR_BYTES > MOST {
        return None;
    }
    let cars = ptr::with_exposed_provenance_mut::<u8>(start);
    // SAFETY: the caller has the cars to itself, and their start and end were read right above.
    let cars = unsafe { slice::from_raw_parts_mut(cars, bytes) };
    for car in cars.as_chunks_mut::<SERVER_CAR_BYTES>().0 {
        move_one(car, seconds);
    }
    Some(())
}

fn move_one(car: &mut [u8], seconds: f32) -> Option<()> {
    let numbers = |at: usize| -> Option<[f32; 3]> {
        let (numbers, _) = car.get(at..)?.as_chunks();
        Some(numbers.first_chunk::<3>()?.map(f32::from_le_bytes))
    };
    let (place, speed) = (numbers(SERVER_CAR_PLACE)?, numbers(SERVER_CAR_SPEED)?);
    let (own, _) = car.get_mut(SERVER_CAR_PLACE..)?.as_chunks_mut();
    for (own, (place, speed)) in own.iter_mut().zip(place.into_iter().zip(speed)) {
        *own = (place + speed * seconds).to_le_bytes();
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A car whose place, speed and all between and behind are these.
    fn car(place: [f32; 3], speed: [f32; 3]) -> [u8; SERVER_CAR_BYTES] {
        let mut car = [9; SERVER_CAR_BYTES];
        car[..12].copy_from_slice(place.map(f32::to_le_bytes).as_flattened());
        car[28..40].copy_from_slice(speed.map(f32::to_le_bytes).as_flattened());
        car
    }

    fn list(cars: &mut [u8]) -> [usize; 2] {
        let cars = cars.as_mut_ptr_range();
        [cars.start.expose_provenance(), cars.end.expose_provenance()]
    }

    #[test]
    fn each_car_goes_on_at_its_speed_and_keeps_all_else() {
        let mut cars = [
            car([100.0, 5.0, -8.0], [20.0, -4.0, 2.0]),
            car([7.0, 6.0, 5.0], [0.0; 3]),
        ];
        let list = list(cars.as_flattened_mut());
        // SAFETY: the cars are the test's own, and nothing else touches them until they are read below.
        assert_eq!(unsafe { move_all(list.as_ptr().addr(), 0.5) }, Some(()));
        let moved = car([110.0, 3.0, -7.0], [20.0, -4.0, 2.0]);
        assert_eq!(cars, [moved, car([7.0, 6.0, 5.0], [0.0; 3])]);
    }

    #[test]
    fn a_list_that_is_none_moves_nothing() {
        let first = car([1.0; 3], [1.0; 3]);
        let mut cars = [first; 2];
        let [start, end] = list(cars.as_flattened_mut());
        let too_long = start + (MOST + 1) * SERVER_CAR_BYTES;
        for list in [[end, start], [start, end - 1], [start, too_long], [0, 0]] {
            // SAFETY: none of these is taken for a list, so no car is touched.
            assert_eq!(unsafe { move_all(list.as_ptr().addr(), 0.5) }, None);
        }
        // SAFETY: as above, and no list lies at 8.
        assert_eq!(unsafe { move_all(8, 0.5) }, None);
        assert_eq!(cars, [first; 2]);
        // one car fewer than that is a list
        let mut most = vec![first; MOST];
        let list = list(most.as_flattened_mut());
        // SAFETY: the cars are the test's own, and nothing else touches them.
        assert_eq!(unsafe { move_all(list.as_ptr().addr(), 0.5) }, Some(()));
    }
}
