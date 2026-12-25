//! Moves a car by its own speed and turning, all of it as one piece.
//!
//! The game's physics moves a body through a step by the speed it has at the
//! step's end. So going back by that speed gives the very way the body took,
//! which 99,477 recorded steps showed to 0.2 mm (BUILD-035).

use acevo_hook::frame_moment::Car;

/// The fastest a car is taken to be, in metres a second, and the fastest it
/// is taken to turn, in radians a second. Beyond them the numbers are none.
const FASTEST: f64 = 300.0;
const FASTEST_TURN: f64 = 100.0;

type Vector = [f64; 3];

/// The car moved by `seconds` of the physics' time, or none where its
/// numbers do not say where it would be.
pub fn carried(car: &Car, seconds: f64) -> Option<Car> {
    let speed = car.speed.map(f64::from);
    let turning = car.turning.map(f64::from);
    // no number compares, so one that is none leaves here too
    if !(length(speed) <= FASTEST && length(turning) <= FASTEST_TURN) {
        return None;
    }
    let turn = Turn::new(turning, seconds);
    let [body, ..] = &car.matrices;
    let [.., x, y, z, _] = *body;
    let from = [x, y, z].map(f64::from);
    let to = add(from, scale(speed, seconds));
    let place = |own: [f32; 3]| {
        let out = add(own.map(f64::from), scale(from, -1.0));
        add(to, turn.of(out)).map(narrow)
    };
    let axis = |own: [f32; 3]| turn.of(own.map(f64::from)).map(narrow);
    let matrix = |own: [f32; 16]| {
        let [ax, ay, az, aw, bx, by, bz, bw, cx, cy, cz, cw, x, y, z, w] = own;
        let [ax, ay, az] = axis([ax, ay, az]);
        let [bx, by, bz] = axis([bx, by, bz]);
        let [cx, cy, cz] = axis([cx, cy, cz]);
        let [x, y, z] = place([x, y, z]);
        [ax, ay, az, aw, bx, by, bz, bw, cx, cy, cz, cw, x, y, z, w]
    };
    let moved = Car {
        matrices: car.matrices.map(matrix),
        places: car.places.map(place),
        ..*car
    };
    let of_places = moved.places.as_flattened().iter();
    let mut all = moved.matrices.as_flattened().iter().chain(of_places);
    all.all(|number| number.is_finite()).then_some(moved)
}

/// A turn about an axis through the body's place.
struct Turn {
    axis: Vector,
    sin: f64,
    cos: f64,
}

impl Turn {
    fn new(turning: Vector, seconds: f64) -> Turn {
        let fast = length(turning);
        let (sin, cos) = (fast * seconds).sin_cos();
        // a body that does not turn has no axis, and any does
        let axis = if fast > 0.0 {
            scale(turning, fast.recip())
        } else {
            turning
        };
        Turn { axis, sin, cos }
    }

    /// Rodrigues' formula.
    fn of(&self, own: Vector) -> Vector {
        let across = cross(self.axis, own);
        let along = scale(self.axis, dot(self.axis, own) * (1.0 - self.cos));
        add(add(scale(own, self.cos), scale(across, self.sin)), along)
    }
}

fn dot([ax, ay, az]: Vector, [bx, by, bz]: Vector) -> f64 {
    ax * bx + ay * by + az * bz
}

fn cross([ax, ay, az]: Vector, [bx, by, bz]: Vector) -> Vector {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

fn add([ax, ay, az]: Vector, [bx, by, bz]: Vector) -> Vector {
    [ax + bx, ay + by, az + bz]
}

fn scale(own: Vector, by: f64) -> Vector {
    own.map(|part| part * by)
}

fn length(own: Vector) -> f64 {
    dot(own, own).sqrt()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the game keeps places as f32, and one too large turns infinite, which is looked for"
)]
fn narrow(own: f64) -> f32 {
    own as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const STILL: [f32; 3] = [0.0; 3];

    /// A matrix whose axes are the world's, turned by `angle` about the
    /// height, at `place`.
    fn turned(angle: f32, place: [f32; 3]) -> [f32; 16] {
        let (sin, cos) = angle.sin_cos();
        let [x, y, z] = place;
        [
            cos, 0.0, -sin, 0.0, 0.0, 1.0, 0.0, 0.0, sin, 0.0, cos, 0.0, x, y, z, 1.0,
        ]
    }

    /// A car at `place`, with its wheels and tyres around it.
    fn car(place: [f32; 3], speed: [f32; 3], turning: [f32; 3]) -> Car {
        let [x, y, z] = place;
        let corners = [(0.8, 1.4), (-0.8, 1.4), (0.8, -1.4), (-0.8, -1.4)]
            .map(|(across, along)| [x + across, y - 0.3, z + along]);
        Car {
            // the body, what the wheels hang on and the wheels
            matrices: std::array::from_fn(|part| match part {
                0 => turned(0.0, place),
                1..=4 => turned(0.2, corners[part - 1]),
                _ => turned(1.7, corners[part - 5]),
            }),
            places: std::array::from_fn(|own| match own {
                0 => place,
                _ => corners[own - 1],
            }),
            speed,
            turning,
        }
    }

    /// All places of a car.
    fn places(car: &Car) -> Vec<[f32; 3]> {
        let of_matrices = car
            .matrices
            .iter()
            .map(|matrix| [matrix[12], matrix[13], matrix[14]]);
        of_matrices.chain(car.places).collect()
    }

    fn near(left: [f32; 3], right: [f32; 3], by: f32) -> bool {
        left.iter()
            .zip(right)
            .all(|(left, right)| (left - right).abs() <= by)
    }

    #[test]
    fn at_one_speed_every_part_goes_the_same_way() {
        let own = car([10.0, 1.0, 20.0], [40.0, -2.0, 8.0], STILL);
        for (seconds, way) in [
            (-0.002, [-0.08, 0.004, -0.016]),
            (0.003, [0.12, -0.006, 0.024]),
            (0.0, STILL),
        ] {
            let moved = carried(&own, seconds).unwrap();
            for (from, to) in places(&own).into_iter().zip(places(&moved)) {
                let gone = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
                assert!(near(gone, way, 1e-5), "{gone:?} in {seconds}");
            }
            for (from, to) in own.matrices.iter().zip(&moved.matrices) {
                assert_eq!(from[..12], to[..12]);
            }
            assert_eq!((moved.speed, moved.turning), (own.speed, own.turning));
        }
    }

    #[test]
    fn a_turning_car_turns_about_its_body() {
        // a quarter turn about the height, from the length towards the width
        let turning = [0.0, std::f32::consts::FRAC_PI_2 * 10.0, 0.0];
        let own = car([100.0, 2.0, 50.0], [10.0, 0.0, 0.0], turning);
        let moved = carried(&own, 0.1).unwrap();
        let [body, ..] = moved.matrices;
        assert!(near(
            [body[12], body[13], body[14]],
            [101.0, 2.0, 50.0],
            1e-4
        ));
        // the axis along the length now points across, the one across backwards
        assert!(near([body[8], body[9], body[10]], [1.0, 0.0, 0.0], 1e-6));
        assert!(near([body[0], body[1], body[2]], [0.0, 0.0, -1.0], 1e-6));
        assert!(near([body[4], body[5], body[6]], [0.0, 1.0, 0.0], 1e-6));
        // the tyre in front on one side, 0.8 across and 1.4 along
        assert!(near(moved.places[1], [101.0 + 1.4, 1.7, 50.0 - 0.8], 1e-4));
        assert_eq!([body[3], body[7], body[11], body[15]], [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_step_back_undoes_a_step_ahead() {
        let own = car([50.0, 5.0, -30.0], [30.0, 1.0, -12.0], [0.3, 2.5, -0.4]);
        let there = carried(&own, 0.003).unwrap();
        let back = carried(&there, -0.003).unwrap();
        for (from, to) in own
            .matrices
            .as_flattened()
            .iter()
            .zip(back.matrices.as_flattened())
        {
            assert!((from - to).abs() < 1e-5, "{from} came back as {to}");
        }
    }

    #[test]
    fn a_car_s_parts_keep_their_places_to_each_other() {
        let own = car([200.0, 9.0, 80.0], [55.0, 3.0, -20.0], [1.0, -3.0, 2.0]);
        let apart = |car: &Car| {
            let all = places(car);
            let mut apart = Vec::new();
            for a in &all {
                for b in &all {
                    let square: f32 = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum();
                    apart.push(square.sqrt());
                }
            }
            apart
        };
        let moved = carried(&own, -0.003).unwrap();
        for (before, after) in apart(&own).into_iter().zip(apart(&moved)) {
            assert!(
                (before - after).abs() < 1e-4,
                "{before} apart became {after}"
            );
        }
        // and the axes of each stay as long as they were and square to each other
        for matrix in &moved.matrices {
            let rows = [&matrix[0..3], &matrix[4..7], &matrix[8..11]];
            for (a, one) in rows.iter().enumerate() {
                for (b, other) in rows.iter().enumerate() {
                    let along: f32 = one.iter().zip(*other).map(|(one, other)| one * other).sum();
                    let expected = if a == b { 1.0 } else { 0.0 };
                    assert!((along - expected).abs() < 1e-6);
                }
            }
        }
    }

    #[test]
    fn a_car_set_to_another_place_goes_by_its_speed_there() {
        // it stood 8 m away a step ago and stands still now
        let own = car([500.0, 3.0, 500.0], STILL, STILL);
        assert_eq!(carried(&own, -0.003), Some(own));
    }

    #[test]
    fn numbers_that_are_none_leave_the_car() {
        let fine = [10.0, 0.0, 0.0];
        for (speed, turning) in [
            ([f32::NAN, 0.0, 0.0], STILL),
            ([0.0, f32::INFINITY, 0.0], STILL),
            ([0.0, 0.0, 300.5], STILL),
            (fine, [f32::NAN, 0.0, 0.0]),
            (fine, [0.0, 100.5, 0.0]),
        ] {
            let own = car([1.0, 2.0, 3.0], speed, turning);
            assert_eq!(carried(&own, -0.002), None, "{speed:?} {turning:?}");
        }
        // the fastest there are still count
        for (speed, turning) in [([300.0, 0.0, 0.0], STILL), (fine, [0.0, 0.0, -100.0])] {
            assert!(carried(&car([1.0, 2.0, 3.0], speed, turning), -0.002).is_some());
        }
        let mut lost = car([1.0, 2.0, 3.0], fine, STILL);
        lost.places[3] = [f32::NAN; 3];
        assert_eq!(carried(&lost, -0.002), None);
        let mut lost = car([1.0, 2.0, 3.0], fine, STILL);
        lost.matrices[4][13] = f32::INFINITY;
        assert_eq!(carried(&lost, -0.002), None);
        assert_eq!(carried(&car([1.0, 2.0, 3.0], fine, STILL), f64::NAN), None);
    }
}
