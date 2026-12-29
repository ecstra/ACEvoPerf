//! One car as the physics hands it to a frame, read and written where it
//! lies.

use std::{array, ptr};

use engine::process::read_words;

use crate::interpolation::places;

/// The most cars a list is read for, far above what the game has.
const MOST: usize = 1_024;

/// The matrices of a car, of 16 numbers each.
const MATRICES: usize = 9;

/// Where in a car the last place the mod reads ends.
const END: usize = places::CAR_GROUND + 4 * 12;

/// A car as the game has it, up to there.
pub(super) type Laid = [f32; END / 4];

/// What of a car stands in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    /// Its body, what its four wheels hang on and the wheels, each with
    /// three axes and its place as rows of four.
    pub matrices: [[f32; 16]; MATRICES],
    /// Its body's place once more, and where its four tyres touch the
    /// ground, in metres.
    pub places: [[f32; 3]; 5],
    /// In metres a second.
    pub speed: [f32; 3],
    /// In radians a second, about an axis of the world.
    pub turning: [f32; 3],
}

/// Where each car of the list at `list` starts, or nothing where it does not
/// read as one.
pub(super) fn cars(list: usize) -> Option<impl ExactSizeIterator<Item = usize>> {
    let [start, end] = read_words(list)?;
    let bytes = usize::try_from(end.checked_sub(start)?).ok()?;
    let start = usize::try_from(start).ok()?;
    let count = bytes / places::CAR_BYTES;
    (bytes.is_multiple_of(places::CAR_BYTES) && count <= MOST)
        .then(|| (0..count).map(move |car| start + car * places::CAR_BYTES))
}

/// The numbers of the car at `car`, right where they lie. Windows' own way of
/// writing to a process looks through the whole block of memory a place lies
/// in. That took half a millisecond a car, under the lock the physics waits
/// for.
///
/// # Safety
///
/// `car` is one of those [`cars`] names of a list the game has just filled,
/// and nobody else reads or writes it as long as the answer lives.
pub(super) unsafe fn laid<'a>(car: usize) -> Option<&'a mut Laid> {
    let laid = ptr::with_exposed_provenance_mut::<Laid>(car);
    if !laid.is_aligned() {
        return None;
    }
    // SAFETY: the caller has the car to itself, it is longer than what is read of it, and a null one is none.
    unsafe { laid.as_mut() }
}

/// What of the car stands in the world.
pub(super) fn read(laid: &Laid) -> Car {
    let matrix = |number: usize| numbers(laid, places::CAR_MATRICES + number * 64);
    let ground = |tyre: usize| numbers(laid, places::CAR_GROUND + tyre * 12);
    Car {
        matrices: array::from_fn(matrix),
        places: [
            numbers(laid, places::CAR_PLACE),
            ground(0),
            ground(1),
            ground(2),
            ground(3),
        ],
        speed: numbers(laid, places::CAR_SPEED),
        turning: numbers(laid, places::CAR_TURNING),
    }
}

/// Writes what stands in the world back into the car. Its speed and its
/// turning stay.
pub(super) fn write(laid: &mut Laid, moved: &Car) {
    let [place, ground @ ..] = &moved.places;
    for (at, numbers) in [
        (places::CAR_MATRICES, moved.matrices.as_flattened()),
        (places::CAR_PLACE, &place[..]),
        (places::CAR_GROUND, ground.as_flattened()),
    ] {
        for (own, number) in laid.iter_mut().skip(at / 4).zip(numbers) {
            *own = *number;
        }
    }
}

/// The `N` numbers from the byte `at` on.
fn numbers<const N: usize>(laid: &Laid, at: usize) -> [f32; N] {
    array::from_fn(|more| laid.get(at / 4 + more).copied().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A car whose every number is its own place in it, as an `f32`.
    fn own() -> Laid {
        run(0)
    }

    /// The numbers from `at` on.
    fn run<const N: usize>(at: usize) -> [f32; N] {
        std::array::from_fn(|more| f32::from(u16::try_from(at / 4 + more).unwrap()))
    }

    #[test]
    fn a_car_is_taken_where_it_lies_and_no_place_is_none() {
        let mut two = [own(), own()];
        let at = (&raw mut two[1]).expose_provenance();
        // SAFETY: the second car is the test's own, and nothing else touches it until the numbers are read below.
        let laid = unsafe { laid(at) }.unwrap();
        assert_eq!(*laid, own());
        laid[5] = -1.0;
        assert_eq!((two[0][5], two[1][5]), (5.0, -1.0));
        for none in [0, at + 1, at + 2] {
            // SAFETY: none of them is taken for a car.
            assert!(unsafe { super::laid(none) }.is_none(), "{none:X}");
        }
    }

    #[test]
    fn a_car_comes_with_its_matrices_its_places_and_its_speeds() {
        let read = read(&own());
        for (matrix, at) in read.matrices.iter().zip((0x14..).step_by(0x40)) {
            assert_eq!(*matrix, run(at), "at {at:#X}");
        }
        for (place, at) in read.places.iter().zip([0x2D4, 0x5D0, 0x5DC, 0x5E8, 0x5F4]) {
            assert_eq!(*place, run(at), "at {at:#X}");
        }
        assert_eq!(read.speed, run(0x2C8));
        assert_eq!(read.turning, run(0x2F8));
    }

    #[test]
    fn a_car_is_read_up_to_its_last_tyre_s_place_and_no_further() {
        // what lies behind it need not be there to be read
        assert_eq!(END, 0x600);
        assert_eq!(size_of::<Laid>(), 0x600);
    }

    #[test]
    fn only_what_stands_in_the_world_is_written_back() {
        let mut car = own();
        let mut moved = read(&car);
        for value in moved.matrices.as_flattened_mut() {
            *value = -*value;
        }
        for value in moved.places.as_flattened_mut() {
            *value = -*value;
        }
        moved.speed = [9_999.0; 3];
        moved.turning = [9_999.0; 3];
        write(&mut car, &moved);
        for (at, (number, own)) in (0..).step_by(4).zip(car.into_iter().zip(own())) {
            let world = [0x14..0x254, 0x2D4..0x2E0, 0x5D0..0x600]
                .iter()
                .any(|run| run.contains(&at));
            let left = if world { -own } else { own };
            assert_eq!(number, left, "at {at:#X}");
        }
    }

    fn starts(ends: [usize; 2]) -> Option<Vec<usize>> {
        cars(ends.as_ptr().addr()).map(Iterator::collect)
    }

    #[test]
    fn a_list_names_the_start_of_each_of_its_cars() {
        let each = places::CAR_BYTES;
        assert_eq!(starts([0x1000, 0x1000]), Some(vec![]));
        assert_eq!(
            starts([0x1000, 0x1000 + 3 * each]),
            Some(vec![0x1000, 0x1000 + each, 0x1000 + 2 * each])
        );
        // an end before the start, one inside a car, the most cars and one more
        assert_eq!(starts([0x1000 + each, 0x1000]), None);
        assert_eq!(starts([0x1000, 0x1000 + each + 4]), None);
        let most = starts([0x1000, 0x1000 + MOST * each]).unwrap();
        assert_eq!(most.len(), MOST);
        assert_eq!(starts([0x1000, 0x1000 + (MOST + 1) * each]), None);
        assert!(cars(0).is_none());
    }
}
