//! One car as the physics hands it to a frame, read and written where it
//! lies.

use acevo_sys::game::layout;

use crate::process::{read_memory, read_words, write_memory};

/// The most cars a list is read for, far above what the game has.
const MOST: usize = 1_024;

/// The matrices of a car, of 16 numbers each.
const MATRICES: usize = 9;

/// Where in a car the last place the mod reads ends.
const END: usize = layout::CAR_GROUND + 4 * 12;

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
    let count = bytes / layout::CAR_BYTES;
    (bytes.is_multiple_of(layout::CAR_BYTES) && count <= MOST)
        .then(|| (0..count).map(move |car| start + car * layout::CAR_BYTES))
}

/// The car at `car`.
pub(super) fn read(car: usize) -> Option<Car> {
    let mut bytes = [0; END];
    if !read_memory(car, &mut bytes) {
        return None;
    }
    let matrices: [f32; 16 * MATRICES] = numbers(&bytes, layout::CAR_MATRICES)?;
    let (matrices, _) = matrices.as_chunks();
    let ground: [f32; 12] = numbers(&bytes, layout::CAR_GROUND)?;
    let (ground, _) = ground.as_chunks();
    let &[a, b, c, d] = ground.first_chunk()?;
    Some(Car {
        matrices: *matrices.first_chunk()?,
        places: [numbers(&bytes, layout::CAR_PLACE)?, a, b, c, d],
        speed: numbers(&bytes, layout::CAR_SPEED)?,
        turning: numbers(&bytes, layout::CAR_TURNING)?,
    })
}

/// Writes what stands in the world back into the car at `car`. Its speed and
/// its turning stay.
pub(super) fn write(car: usize, moved: &Car) -> bool {
    let [place, ground @ ..] = &moved.places;
    [
        (layout::CAR_MATRICES, moved.matrices.as_flattened()),
        (layout::CAR_PLACE, &place[..]),
        (layout::CAR_GROUND, ground.as_flattened()),
    ]
    .into_iter()
    .all(|(at, numbers)| {
        let bytes: Vec<u8> = numbers.iter().flat_map(|own| own.to_le_bytes()).collect();
        car.checked_add(at)
            .is_some_and(|address| write_memory(address, &bytes))
    })
}

/// The `N` numbers from `at` on.
fn numbers<const N: usize>(bytes: &[u8], at: usize) -> Option<[f32; N]> {
    let (words, _) = bytes.get(at..)?.as_chunks();
    let words: &[[u8; 4]; N] = words.first_chunk()?;
    Some(words.map(f32::from_le_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A car whose every number is its own place in it, as an `f32`.
    fn laid() -> Vec<u8> {
        (0..layout::CAR_BYTES / 4)
            .flat_map(|number| f32::from(u16::try_from(number).unwrap()).to_le_bytes())
            .collect()
    }

    fn number(car: &[u8], at: usize) -> f32 {
        f32::from_le_bytes(car[at..at + 4].try_into().unwrap())
    }

    /// The numbers from `at` on.
    fn run<const N: usize>(at: usize) -> [f32; N] {
        std::array::from_fn(|more| f32::from(u16::try_from(at / 4 + more).unwrap()))
    }

    #[test]
    fn a_car_comes_with_its_matrices_its_places_and_its_speeds() {
        let car = laid();
        let read = read(car.as_ptr().addr()).unwrap();
        for (matrix, at) in read.matrices.iter().zip((0x14..).step_by(0x40)) {
            assert_eq!(*matrix, run(at), "at {at:#X}");
        }
        for (place, at) in read.places.iter().zip([0x2D4, 0x5D0, 0x5DC, 0x5E8, 0x5F4]) {
            assert_eq!(*place, run(at), "at {at:#X}");
        }
        assert_eq!(read.speed, run(0x2C8));
        assert_eq!(read.turning, run(0x2F8));
        assert_eq!(super::read(0), None);
        assert_eq!(super::read(usize::MAX), None);
    }

    #[test]
    fn a_car_is_read_up_to_its_last_tyre_s_place_and_no_further() {
        // what lies behind it need not be there to be read
        assert_eq!(END, 0x600);
    }

    #[test]
    fn only_what_stands_in_the_world_is_written_back() {
        let car = laid();
        let at = car.as_ptr().addr();
        let mut moved = read(at).unwrap();
        for value in moved.matrices.as_flattened_mut() {
            *value = -*value;
        }
        for value in moved.places.as_flattened_mut() {
            *value = -*value;
        }
        moved.speed = [9_999.0; 3];
        moved.turning = [9_999.0; 3];
        assert!(write(at, &moved));
        for (at, own) in (0..layout::CAR_BYTES)
            .step_by(4)
            .zip(laid().chunks(4).map(|bytes| number(bytes, 0)))
        {
            let world = [0x14..0x254, 0x2D4..0x2E0, 0x5D0..0x600]
                .iter()
                .any(|run| run.contains(&at));
            let left = if world { -own } else { own };
            assert_eq!(number(&car, at), left, "at {at:#X}");
        }
        assert!(!write(0, &moved));
        assert!(!write(usize::MAX, &moved));
    }

    fn starts(ends: [usize; 2]) -> Option<Vec<usize>> {
        cars(ends.as_ptr().addr()).map(Iterator::collect)
    }

    #[test]
    fn a_list_names_the_start_of_each_of_its_cars() {
        let each = layout::CAR_BYTES;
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
