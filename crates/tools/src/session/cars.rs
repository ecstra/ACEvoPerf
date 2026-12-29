//! The steps of the physics with the player's car in each, from
//! `acevo_cars.bin`, and where and how fast it drove, second by second.

use std::collections::BTreeMap;

use super::{Clock, whole};

pub(super) const FILE: &str = "acevo_cars.bin";

/// Where a car's own bytes hold its place and its speed, three floats each.
/// The recording keeps them as the game had them.
const PLACE: usize = 0x44;
const SPEED: usize = 0x2C8;

/// A car no faster than this counts as standing, in metres a second, some 20
/// kilometres an hour.
const STANDS: f64 = 5.5;

/// The side of a square of the map two drives are held against each other
/// in, in metres.
const SQUARE: f64 = 64.0;

/// One step of the physics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// When it was done, in seconds since midnight.
    pub at: f64,
    /// Its end by the clock the frames go by, in milliseconds.
    pub end_ms: f64,
    pub cars: u32,
    /// The player's car, none where the physics had none.
    pub own: Option<Body>,
}

/// Where a car is, in metres, and how fast it goes, in metres a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub place: [f64; 3],
    pub speed: [f64; 3],
}

impl Body {
    /// Metres a second.
    pub fn pace(&self) -> f64 {
        length(self.speed)
    }
}

pub fn length([x, y, z]: [f64; 3]) -> f64 {
    (x * x + y * y + z * z).sqrt()
}

/// Takes the next bytes off the front.
fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (first, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*first)
}

/// Three floats that begin at this byte.
fn three(bytes: &[u8], at: usize) -> Option<[f64; 3]> {
    let mut bytes = bytes.get(at..)?;
    let mut next = || take(&mut bytes).map(|four| f64::from(f32::from_le_bytes(four)));
    Some([next()?, next()?, next()?])
}

/// Reads the steps. A recording that breaks off in one ends before it.
pub(super) fn read(mut bytes: &[u8], clock: &Clock) -> Vec<Step> {
    let mut steps = Vec::new();
    while let Some(step) = read_step(&mut bytes, clock) {
        steps.push(step);
    }
    steps
}

fn read_step(bytes: &mut &[u8], clock: &Clock) -> Option<Step> {
    let counter = i64::from_le_bytes(take(bytes)?);
    let end_ms = f64::from_le_bytes(take(bytes)?);
    // the physics' own time, which stands in a pause as the end does not
    take::<8>(bytes)?;
    let cars = u32::from_le_bytes(take(bytes)?);
    let size = usize::try_from(u32::from_le_bytes(take(bytes)?)).ok()?;
    let (own, rest) = bytes.split_at_checked(size)?;
    *bytes = rest;
    Some(Step {
        at: clock.seconds(counter),
        end_ms,
        cars,
        own: three(own, PLACE)
            .zip(three(own, SPEED))
            .map(|(place, speed)| Body { place, speed }),
    })
}

/// A square of the map and the way through it, one of eight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    x: i64,
    z: i64,
    way: i64,
}

/// What the player's car did in one second.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Second {
    drives: bool,
    place: Place,
}

/// Where the player's car drove, second by second of the day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    seconds: BTreeMap<i64, Second>,
}

impl Drive {
    pub fn of(steps: &[Step]) -> Drive {
        let mut seconds = BTreeMap::new();
        for step in steps {
            if let Some(own) = &step.own {
                let [x, _, z] = own.place.map(|metres| whole((metres / SQUARE).round()));
                let [ahead_x, _, ahead_z] = own.speed;
                let eighth = std::f64::consts::FRAC_PI_4;
                let way = whole((ahead_z.atan2(ahead_x) / eighth).round()).rem_euclid(8);
                let second = Second {
                    drives: own.pace() > STANDS,
                    place: Place { x, z, way },
                };
                // the last step of a second stands for it
                seconds.insert(whole(step.at.floor()), second);
            }
        }
        Drive { seconds }
    }

    /// Whether the car drives at this second of the day.
    pub fn drives(&self, at: f64) -> bool {
        self.place(at).is_some()
    }

    /// Whether it drives there and two seconds to either side, so nothing of
    /// a pause, a load or a start is near.
    pub fn drives_on(&self, at: f64) -> bool {
        let first = at - 2.0;
        (0..5).all(|second| self.drives(first + f64::from(second)))
    }

    /// Where it drives at this second of the day, and which way.
    pub fn place(&self, at: f64) -> Option<Place> {
        let second = self.seconds.get(&whole(at.floor()))?;
        second.drives.then_some(second.place)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::session::tests::clock;

    /// One step as the recorder writes it, with the player's car where it is
    /// told to be, and none where it is told nothing.
    pub(crate) fn step_bytes(counter: i64, end_ms: f64, cars: u32, own: Option<Body>) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend(counter.to_le_bytes());
        bytes.extend(end_ms.to_le_bytes());
        bytes.extend(0.0_f64.to_le_bytes());
        bytes.extend(cars.to_le_bytes());
        let mut car = vec![0_u8; if own.is_some() { 0xB28 } else { 0 }];
        if let Some(Body { place, speed }) = own {
            for (at, three) in [(PLACE, place), (SPEED, speed)] {
                for (number, slot) in three.into_iter().zip(car[at..].chunks_mut(4)) {
                    #[expect(clippy::cast_possible_truncation, reason = "made up small numbers")]
                    slot.copy_from_slice(&(number as f32).to_le_bytes());
                }
            }
        }
        bytes.extend(u32::try_from(car.len()).unwrap().to_le_bytes());
        bytes.extend(car);
        bytes
    }

    /// A car at `x` that goes along it at so many metres a second.
    pub(crate) fn along(x: f64, pace: f64) -> Body {
        Body {
            place: [x, 2.0, 3.0],
            speed: [pace, 0.0, 0.0],
        }
    }

    #[test]
    fn each_step_has_its_time_its_cars_and_the_player_s_own() {
        let own = Body {
            place: [100.5, 20.0, -30.25],
            speed: [3.0, 0.0, -4.0],
        };
        let mut bytes = step_bytes(100_000_000, 1000.0, 0, None);
        bytes.extend(step_bytes(100_030_000, 1003.0, 28, Some(own)));
        let whole = bytes.len();
        bytes.extend(step_bytes(100_060_000, 1006.0, 28, Some(own)));
        // the game went down as the last step was written
        bytes.truncate(whole + 500);
        let steps = read(&bytes, &clock());
        assert_eq!(steps.len(), 2);
        assert_eq!((steps[0].own, steps[0].cars), (None, 0));
        assert_eq!((steps[1].own, steps[1].cars), (Some(own), 28));
        assert!((steps[1].end_ms - 1003.0).abs() < 1e-9);
        assert!((steps[1].at - 36_001.003).abs() < 1e-6, "{}", steps[1].at);
        assert!((own.pace() - 5.0).abs() < 1e-9);
    }

    fn step(at: f64, own: Body) -> Step {
        Step {
            at,
            end_ms: 0.0,
            cars: 1,
            own: Some(own),
        }
    }

    #[test]
    fn a_car_drives_once_it_is_faster_than_a_crawl() {
        let drive = Drive::of(&[
            step(10.1, along(0.0, 0.0)),
            // the last step of a second stands for it
            step(10.9, along(0.0, 5.6)),
            step(11.0, along(0.0, 5.5)),
        ]);
        assert!(drive.drives(10.0) && drive.drives(10.99));
        assert!(!drive.drives(11.5));
        assert!(!drive.drives(12.0));
    }

    #[test]
    fn a_car_drives_on_where_two_seconds_to_either_side_do_too() {
        let seconds = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];
        let steps: Vec<Step> = seconds.map(|at| step(at, along(0.0, 9.0))).into();
        let drive = Drive::of(&steps);
        let on: Vec<bool> = (1..=8).map(|at| drive.drives_on(f64::from(at))).collect();
        assert_eq!(on, [false, false, true, true, false, false, false, false]);
        // any one of the five that is missing is enough
        for missing in 1..=5 {
            let seconds = (1..=5).filter(|&second| second != missing);
            let steps: Vec<Step> = seconds
                .map(|second| step(f64::from(second), along(0.0, 9.0)))
                .collect();
            assert!(!Drive::of(&steps).drives_on(3.0), "{missing}");
        }
    }

    #[test]
    fn the_pace_goes_by_all_three_ways() {
        let own = Body {
            place: [0.0; 3],
            speed: [2.0, -3.0, 6.0],
        };
        assert!((own.pace() - 7.0).abs() < 1e-9);
    }

    #[test]
    fn a_place_is_a_square_of_64_metres_and_one_of_eight_ways() {
        let at = |place, speed| {
            let drive = Drive::of(&[step(1.0, Body { place, speed })]);
            drive.place(1.0).unwrap()
        };
        let [east, north, west] = [[9.0, 0.0, 0.0], [0.0, 0.0, 9.0], [-9.0, 0.0, -0.1]];
        let here = at([130.0, 0.0, -60.0], east);
        assert_eq!(
            here,
            Place {
                x: 2,
                z: -1,
                way: 0
            }
        );
        // the height counts for nothing, nor a few metres
        assert_eq!(at([120.0, 50.0, -70.0], east), here);
        assert_ne!(at([190.0, 0.0, -60.0], east), here);
        assert_ne!(at([130.0, 0.0, 10.0], east), here);
        assert_eq!(at([130.0, 0.0, -60.0], north).way, 2);
        assert_eq!(at([130.0, 0.0, -60.0], west).way, 4);
    }
}
