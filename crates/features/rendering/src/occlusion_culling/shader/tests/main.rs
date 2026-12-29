//! The culling shader the mod ships, run on Windows' software graphics card.

#![cfg(test)]

mod against_the_game;
mod scene;

use rendering::occlusion_culling::shader::CULLING;
use scene::{
    AT_ORIGIN, Camera, Car, Cuboid, Culling, Instance, Kept, Level, Object, Point, STANDING, Scene,
    cuboid,
};

const STILL: Camera = AT_ORIGIN;

/// A frame ago the camera stood `from` its place now.
const fn came(from: Point) -> Camera {
    Camera {
        at: from,
        ..AT_ORIGIN
    }
}

const fn turned(degrees: f32) -> Camera {
    Camera {
        degrees,
        ..AT_ORIGIN
    }
}

/// A wall across the whole view.
const fn wall(distance: f32) -> Cuboid {
    cuboid(
        [-5000.0, -5000.0, distance],
        [5000.0, 5000.0, distance + 0.5],
    )
}

/// A wall that covers everything to the left of `edge`.
const fn left_of(edge: f32) -> Cuboid {
    cuboid([-1000.0, -1000.0, 10.0], [edge, 1000.0, 10.1])
}

/// A wall that covers everything to the right of `edge`.
const fn right_of(edge: f32) -> Cuboid {
    cuboid([edge, -1000.0, 10.0], [1000.0, 1000.0, 10.1])
}

/// A thing four metres wide and three high that starts at this distance.
const fn thing(left: f32, distance: f32) -> Cuboid {
    cuboid([left, -1.5, distance], [left + 4.0, 1.5, distance + 4.0])
}

/// A thin one, a sign or a fence.
const fn thin(left: f32, distance: f32) -> Cuboid {
    cuboid([left, -1.5, distance], [left + 2.0, 1.5, distance + 0.2])
}

/// The tail of the car the camera follows, 2 m wide and 5.5 m ahead of where
/// the camera stood 1.4 m ago. It goes as fast as the camera.
const CAR_FOLLOWED: Cuboid = cuboid([-1.0, -1.2, 4.1], [1.0, 1.0, 4.2]);
const FOLLOWING: Camera = came([0.0, 0.0, -1.4]);

/// A tuft of grass 9 m ahead with its left end and its lower one here. The
/// car's right edge and its roof are at 1.64 m there.
const fn tuft(left: f32, low: f32) -> Cuboid {
    cuboid([left, low, 9.0], [left + 0.08, low + 0.08, 9.1])
}

const DRAWN: bool = true;
const HIDDEN: bool = false;

/// What stood where a frame ago, the object, the camera of that frame and
/// whether the object is drawn now, seen from the origin.
const DEPTH_CASES: &[(&str, &[Cuboid], Cuboid, Camera, bool)] = &[
    ("nothing in front", &[], thing(-2.0, 30.0), STILL, DRAWN),
    (
        "a wall in front",
        &[wall(10.0)],
        thing(-2.0, 30.0),
        STILL,
        HIDDEN,
    ),
    (
        "a far wall in front",
        &[wall(300.0)],
        thing(-2.0, 330.0),
        STILL,
        HIDDEN,
    ),
    (
        "a wall behind",
        &[wall(50.0)],
        thing(-2.0, 30.0),
        STILL,
        DRAWN,
    ),
    (
        "half beside a wall",
        &[left_of(0.0)],
        thing(-2.0, 30.0),
        STILL,
        DRAWN,
    ),
    (
        "all behind that wall",
        &[left_of(0.0)],
        thing(-8.0, 30.0),
        STILL,
        HIDDEN,
    ),
    (
        "seen through a gap between two walls",
        &[left_of(-0.2), right_of(0.2)],
        thing(-2.0, 30.0),
        STILL,
        DRAWN,
    ),
    // its own place of a frame ago covers a car that moves away
    (
        "a car 2 m farther",
        &[thing(-2.0, 20.0)],
        thing(-2.0, 22.0),
        STILL,
        DRAWN,
    ),
    (
        "3.1 m behind a wall at 20 m",
        &[wall(20.0)],
        thing(-2.0, 23.1),
        STILL,
        DRAWN,
    ),
    (
        "3.3 m behind a wall at 20 m",
        &[wall(20.0)],
        thing(-2.0, 23.3),
        STILL,
        HIDDEN,
    ),
    (
        "5.9 m behind a wall at 300 m",
        &[wall(300.0)],
        thing(-2.0, 305.9),
        STILL,
        DRAWN,
    ),
    (
        "6.2 m behind a wall at 300 m",
        &[wall(300.0)],
        thing(-2.0, 306.2),
        STILL,
        HIDDEN,
    ),
    (
        "31 m behind a wall at 3 km",
        &[wall(3000.0)],
        thing(-2.0, 3031.0),
        STILL,
        DRAWN,
    ),
    (
        "35 m behind a wall at 3 km",
        &[wall(3000.0)],
        thing(-2.0, 3035.0),
        STILL,
        HIDDEN,
    ),
    // the camera came from the left, so it now looks past the wall's edge
    (
        "before the camera moves right",
        &[left_of(0.0)],
        thin(-3.0, 30.0),
        STILL,
        HIDDEN,
    ),
    (
        "the camera moved 1 m right",
        &[left_of(0.0)],
        thin(-1.0, 30.0),
        came([-1.0, 0.0, 0.0]),
        DRAWN,
    ),
    (
        "moved right, far behind the wall",
        &[left_of(0.0)],
        thin(-12.0, 30.0),
        came([-1.0, 0.0, 0.0]),
        HIDDEN,
    ),
    (
        "the camera moved 1 m up",
        &[cuboid([-1000.0, -1000.0, 10.0], [1000.0, 0.8, 10.1])],
        thin(-1.0, 30.0),
        came([0.0, -1.0, 0.0]),
        DRAWN,
    ),
    // a wall to the right opens up as the camera comes nearer
    (
        "before the camera moves forward",
        &[right_of(3.4)],
        thin(12.0, 30.0),
        STILL,
        HIDDEN,
    ),
    (
        "the camera moved 3 m forward",
        &[right_of(3.4)],
        thin(10.0, 30.0),
        came([0.0, 0.0, -3.0]),
        DRAWN,
    ),
    (
        "moved forward behind a whole wall",
        &[wall(10.0)],
        thing(-2.0, 30.0),
        came([0.0, 0.0, -1.4]),
        HIDDEN,
    ),
    // the wall at 20 m is the farthest cover, and the edge the camera now
    // looks past is on the nearer one
    (
        "past a near wall beside a far one",
        &[
            cuboid([-3.5, -1000.0, 10.0], [0.0, 1000.0, 10.1]),
            cuboid([-1000.0, -1000.0, 20.0], [-3.0, 1000.0, 20.1]),
        ],
        cuboid([-9.0, -1.5, 30.0], [1.5, 1.5, 30.2]),
        came([-3.0, 0.0, 0.0]),
        DRAWN,
    ),
    (
        "around a camera that went through the wall",
        &[wall(-8.0)],
        cuboid([-2.0, -1.5, -4.0], [2.0, 1.5, 30.0]),
        came([0.0, 0.0, -10.0]),
        DRAWN,
    ),
    (
        "grass behind the car the camera follows",
        &[CAR_FOLLOWED],
        tuft(0.8, -0.9),
        FOLLOWING,
        HIDDEN,
    ),
    (
        "grass that came out beside that car",
        &[CAR_FOLLOWED],
        tuft(1.68, -0.9),
        FOLLOWING,
        DRAWN,
    ),
    (
        "grass that came out over that car's roof",
        &[CAR_FOLLOWED],
        tuft(0.3, 1.68),
        FOLLOWING,
        DRAWN,
    ),
    // both turned left by 3 degrees, so the car stands where it stood in the
    // picture and the world moved behind it
    (
        "grass that came out beside that car in a corner",
        &[cuboid([-0.711, -1.2, 4.04], [1.286, 1.0, 4.14])],
        tuft(1.7, -0.9),
        Camera {
            degrees: 3.0,
            ..FOLLOWING
        },
        DRAWN,
    ),
    (
        "behind a leaf the camera flew through",
        &[wall(-0.2)],
        thing(-2.0, 30.0),
        came([0.0, 0.0, -0.5]),
        DRAWN,
    ),
    (
        "around the camera",
        &[wall(10.0)],
        cuboid([-1.0; 3], [1.0, 1.0, 30.0]),
        STILL,
        DRAWN,
    ),
    (
        "a teleport",
        &[wall(510.0)],
        thing(-2.0, 530.0),
        came([0.0, 0.0, 500.0]),
        DRAWN,
    ),
    // half of it was outside the last picture
    (
        "over the edge, looking still",
        &[wall(10.0)],
        thing(28.0, 30.0),
        STILL,
        HIDDEN,
    ),
    (
        "over the edge, the picture shifted for smoothing",
        &[wall(10.0)],
        thing(28.0, 30.0),
        Camera {
            shifted_pixels: 1.0,
            ..AT_ORIGIN
        },
        HIDDEN,
    ),
    (
        "over the edge, turned",
        &[wall(10.0)],
        thing(28.0, 30.0),
        turned(-2.0),
        DRAWN,
    ),
    // the lines of sight start inside the last picture and end outside it
    (
        "came in from the side, turned and moved left",
        &[cuboid([-5000.0, -5000.0, 20.0], [18.9, 5000.0, 20.1])],
        cuboid([29.0, -1.5, 30.0], [29.8, 1.5, 30.2]),
        Camera {
            at: [2.0, 0.0, 0.0],
            degrees: -5.0,
            ..AT_ORIGIN
        },
        DRAWN,
    ),
    (
        "came in from the side, moved right",
        &[left_of(5.5)],
        thin(27.0, 30.0),
        came([-5.0, 0.0, 0.0]),
        DRAWN,
    ),
    (
        "over the edge, moved right",
        &[left_of(5.5)],
        thing(24.0, 30.0),
        came([-5.0, 0.0, 0.0]),
        DRAWN,
    ),
    (
        "over the edge, moved back",
        &[left_of(8.2)],
        thing(26.0, 30.0),
        came([0.0, 0.0, 2.0]),
        DRAWN,
    ),
    (
        "over the edge, moved forward",
        &[wall(10.0)],
        thing(28.0, 30.0),
        came([0.0, 0.0, -1.4]),
        HIDDEN,
    ),
    (
        "in the middle, moved back",
        &[wall(10.0)],
        thing(-2.0, 30.0),
        came([0.0, 0.0, 1.4]),
        HIDDEN,
    ),
    (
        "in the middle, turned",
        &[wall(10.0)],
        thing(-2.0, 30.0),
        turned(-2.0),
        HIDDEN,
    ),
    (
        "a camera that looked elsewhere",
        &[wall(10.0)],
        thing(-2.0, 30.0),
        turned(120.0),
        DRAWN,
    ),
    (
        "wider than the picture",
        &[wall(10.0)],
        cuboid([-500.0, -500.0, 30.0], [500.0, 500.0, 40.0]),
        STILL,
        HIDDEN,
    ),
    (
        "wider than a wall with an end",
        &[left_of(5.0)],
        cuboid([-500.0, -500.0, 30.0], [500.0, 500.0, 40.0]),
        STILL,
        DRAWN,
    ),
];

#[test]
fn an_object_is_left_out_only_where_the_last_frame_shows_it_hidden() {
    let culling = Culling::new(CULLING);
    let mut wrong = Vec::new();
    for &(name, covers, object, before, drawn) in DEPTH_CASES {
        // the world lies far from its origin, as the game's does
        let shifted = |[x, y, z]: Point| [x + 4096.0, y + 128.0, z - 2048.0];
        let moved = |bounds: Cuboid| cuboid(shifted(bounds.low), shifted(bounds.high));
        let covers: Vec<_> = covers.iter().map(|&cover| moved(cover)).collect();
        let mut scene = Scene::new(&covers, vec![Object::plain(moved(object))]);
        scene.now.at = shifted([0.0; 3]);
        scene.before = Camera {
            at: shifted(before.at),
            ..before
        };
        if culling.run(&scene).kept.is_empty() == drawn {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "answered wrong: {wrong:?}");
}

/// The car the camera sits in, which came along with it.
const OWN_CAR: Car = Car {
    centre: [0.0; 3],
    half: [1.2, 0.9, 3.2],
    degrees: 0.0,
};
const OTHER_CAR: Car = Car {
    centre: [6.0, 0.0, 20.0],
    ..OWN_CAR
};

/// How far the car went since the last frame, so far that nothing else the
/// last frame saw tells what is hidden now.
const WENT: f32 = 9.7;
const DRIVING: Camera = came([0.0, 0.0, -WENT]);

/// Something in the car this far ahead of the seat and up to this height,
/// where it stood a frame ago.
const fn dashboard(ahead: f32, top: f32) -> Cuboid {
    cuboid([-9.0, -9.0, ahead - WENT], [9.0, top, ahead + 0.01 - WENT])
}

/// The same with an end to its right.
const fn pillar(ahead: f32, right: f32) -> Cuboid {
    cuboid(
        [-9.0, -9.0, ahead - WENT],
        [right, 9.0, ahead + 0.01 - WENT],
    )
}

/// A thing 30 m ahead with its top at this height.
const fn low_thing(top: f32) -> Cuboid {
    cuboid([-2.0, top - 3.0, 30.0], [2.0, top, 32.0])
}

/// A thing 30 m ahead from here to there across.
const fn across(left: f32, right: f32) -> Cuboid {
    cuboid([left, -1.0, 30.0], [right, 1.0, 30.1])
}

const fn driving_and_turned(degrees: f32) -> Camera {
    Camera { degrees, ..DRIVING }
}

/// A sign half a metre wide and high, 30 m ahead with its top at this height.
const fn sign(top: f32) -> Cuboid {
    cuboid([-0.25, top - 0.5, 30.0], [0.25, top, 30.1])
}

/// What the last frame saw in the car, the cars, the object, the last camera
/// and whether the object is drawn. A pixel at 30 m is 12 cm, and there the
/// dashboard's edge is at a height of -4.3 m.
type CarCase = (&'static str, Cuboid, &'static [Car], Cuboid, Camera, bool);
const CAR_CASES: &[CarCase] = &[
    (
        "behind the dashboard",
        dashboard(0.7, -0.1),
        &[OWN_CAR],
        low_thing(-7.0),
        DRIVING,
        HIDDEN,
    ),
    (
        "behind the dashboard, another car first",
        dashboard(0.7, -0.1),
        &[OTHER_CAR, OWN_CAR],
        low_thing(-7.0),
        DRIVING,
        HIDDEN,
    ),
    (
        "behind a leaf, with no car around",
        dashboard(0.7, -0.1),
        &[],
        low_thing(-7.0),
        DRIVING,
        DRAWN,
    ),
    (
        "behind a leaf, the car stands ahead",
        dashboard(0.7, -0.1),
        &[Car {
            centre: [0.0, 0.0, 3.5],
            ..OWN_CAR
        }],
        low_thing(-7.0),
        DRIVING,
        DRAWN,
    ),
    (
        "half over the dashboard",
        dashboard(0.7, -0.1),
        &[OWN_CAR],
        low_thing(-3.0),
        DRIVING,
        DRAWN,
    ),
    // the head shakes a little against the car
    (
        "a sign 4 pixels under the edge",
        dashboard(0.7, -0.1),
        &[OWN_CAR],
        sign(-4.8),
        DRIVING,
        DRAWN,
    ),
    (
        "a sign 24 pixels under the edge",
        dashboard(0.7, -0.1),
        &[OWN_CAR],
        sign(-7.1),
        DRIVING,
        HIDDEN,
    ),
    (
        "2 m behind the dashboard",
        dashboard(0.7, -0.1),
        &[OWN_CAR],
        cuboid([-0.3, -1.3, 2.7], [0.3, -0.8, 2.8]),
        DRIVING,
        DRAWN,
    ),
    (
        "behind the bonnet",
        dashboard(2.5, -0.3),
        &[OWN_CAR],
        low_thing(-7.0),
        DRIVING,
        HIDDEN,
    ),
    (
        "behind a wall before the bonnet",
        dashboard(3.5, -0.3),
        &[OWN_CAR],
        cuboid([-2.0, -6.5, 30.0], [2.0, -5.5, 30.1]),
        DRIVING,
        DRAWN,
    ),
    (
        "behind a fence beside the bonnet",
        dashboard(2.5, 9.0),
        &[OWN_CAR],
        across(18.0, 20.0),
        DRIVING,
        DRAWN,
    ),
    (
        "behind a fence 2.5 m beside the seat",
        dashboard(2.5, 9.0),
        &[Car {
            degrees: 90.0,
            ..OWN_CAR
        }],
        across(-1.0, 1.0),
        DRIVING,
        DRAWN,
    ),
    (
        "behind the pillar",
        pillar(0.7, -0.1),
        &[OWN_CAR],
        across(-16.0, -13.0),
        DRIVING,
        HIDDEN,
    ),
    // the head turns and the pillar stays where it is
    (
        "still behind the pillar, looking to the right",
        pillar(0.7, -0.1),
        &[OWN_CAR],
        across(-16.0, -13.0),
        driving_and_turned(-5.0),
        HIDDEN,
    ),
    (
        "beside the pillar, looking to the right",
        pillar(0.7, 0.1),
        &[OWN_CAR],
        across(5.5, 7.0),
        driving_and_turned(-10.0),
        DRAWN,
    ),
    // the car turned left and took the pillar along, which now ends 8
    // degrees to the left again
    (
        "come out from behind the pillar in a corner",
        pillar(0.7, 0.023),
        &[OWN_CAR],
        across(-2.5, -1.5),
        driving_and_turned(10.0),
        DRAWN,
    ),
    (
        "come in from the side, looking to the left",
        dashboard(0.7, 9.0),
        &[OWN_CAR],
        across(-27.0, -24.0),
        driving_and_turned(20.0),
        DRAWN,
    ),
    (
        "the last camera looked back",
        cuboid([-9.0, -9.0, -0.71 - WENT], [9.0, 9.0, -0.7 - WENT]),
        &[OWN_CAR],
        across(-1.0, 1.0),
        driving_and_turned(180.0),
        DRAWN,
    ),
];

#[test]
fn what_the_own_car_hides_stays_hidden_at_any_speed() {
    let culling = Culling::new(CULLING);
    let mut wrong = Vec::new();
    for &(name, cover, cars, object, before, drawn) in CAR_CASES {
        // the world lies far from its origin, as the game's does
        let shifted = |[x, y, z]: Point| [x + 4096.0, y + 128.0, z - 2048.0];
        let moved = |bounds: Cuboid| cuboid(shifted(bounds.low), shifted(bounds.high));
        let mut scene = Scene::new(&[moved(cover)], vec![Object::plain(moved(object))]);
        scene.now.at = shifted([0.0; 3]);
        scene.before = Camera {
            at: shifted(before.at),
            ..before
        };
        scene.cars = cars
            .iter()
            .map(|&car| Car {
                centre: shifted(car.centre),
                ..car
            })
            .collect();
        if culling.run(&scene).kept.is_empty() == drawn {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "answered wrong: {wrong:?}");
}

/// A cube of 2 m around this place, never tested against the depth.
fn cube_at(at: Point) -> Object {
    Object {
        may_be_hidden: false,
        instances: vec![Instance { at, ..STANDING }],
        ..Object::plain(cuboid([-1.0; 3], [1.0; 3]))
    }
}

/// Two detail levels, the coarser one from this distance.
fn coarser_from(from: f32, fades_over: f32) -> Vec<Level> {
    let level = |from, fades_over| Level {
        from,
        fades_over,
        density: 500,
    };
    vec![level(0.0, 0.0), level(from, fades_over)]
}

/// Changes one thing about a cube that stands 30 m ahead.
type Change = fn(&mut Scene);

/// The detail levels kept, and how much of each is shown out of 63.
type Shown = &'static [(usize, u32)];

const OTHER_CASES: &[(&str, Change, Shown)] = &[
    ("in full view", |_| {}, &[(0, 63)]),
    (
        "beside the view",
        |s| s.objects = vec![cube_at([-40.0, 0.0, 30.0])],
        &[],
    ),
    (
        "above the view",
        |s| s.objects = vec![cube_at([0.0, 20.0, 30.0])],
        &[],
    ),
    (
        "past the far end",
        |s| s.objects = vec![cube_at([0.0, 0.0, 16_000.0])],
        &[],
    ),
    (
        "around the camera, a little behind",
        |s| s.objects = vec![cube_at([0.0, 0.0, -0.95])],
        &[],
    ),
    (
        "the same where the near plane does not count",
        |s| {
            s.objects = vec![cube_at([0.0, 0.0, -0.95])];
            s.draw_past_near_plane = true;
        },
        &[(0, 63)],
    ),
    (
        "seen by the right eye alone",
        |s| {
            s.objects = vec![cube_at([0.0, 0.0, -30.0])];
            s.stereo = true;
            s.before.degrees = 180.0;
        },
        &[(0, 63)],
    ),
    (
        "for two eyes nothing is hidden",
        |s| {
            s.covers = vec![wall(10.0)];
            s.objects[0].may_be_hidden = true;
            s.stereo = true;
        },
        &[(0, 63)],
    ),
    (
        "marked as never hidden",
        |s| s.covers = vec![wall(10.0)],
        &[(0, 63)],
    ),
    (
        "half faded out at its end",
        |s| {
            s.objects[0].drawn_to = 28.0;
            s.objects[0].fade_out_over = 4.0;
        },
        &[(0, 31)],
    ),
    (
        "past its end",
        |s| {
            s.objects[0].drawn_to = 26.0;
            s.objects[0].fade_out_over = 4.0;
        },
        &[],
    ),
    (
        "half way to the coarser level",
        |s| s.objects[0].levels = coarser_from(28.0, 4.0),
        &[(0, 31), (1, 63)],
    ),
    (
        "the coarser level half in",
        |s| s.objects[0].levels = coarser_from(32.0, 4.0),
        &[(0, 63), (1, 31)],
    ),
    (
        "before the coarser level",
        |s| s.objects[0].levels = coarser_from(40.0, 4.0),
        &[(0, 63)],
    ),
    (
        "past the finer level",
        |s| s.objects[0].levels = coarser_from(20.0, 4.0),
        &[(1, 63)],
    ),
    (
        "distances stretched by the setting",
        |s| {
            s.objects[0].levels = coarser_from(20.0, 4.0);
            s.distance_scale = 2.0;
        },
        &[(0, 63)],
    ),
    (
        "half a second after it appeared",
        |s| {
            s.objects[0].appeared_at = 99.5;
            s.objects[0].appears_over = 1.0;
        },
        &[(0, 31)],
    ),
    (
        "a tint half seen through",
        |s| {
            s.objects[0].tinted = true;
            s.objects[0].instances[0].alpha = 128;
        },
        &[(0, 31)],
    ),
    (
        "4 m beside a car",
        |s| {
            s.cars = vec![Car {
                centre: [5.0, 0.0, 30.0],
                half: [1.0; 3],
                degrees: 0.0,
            }];
            s.objects[0].gone_beside_cars = 1.0;
            s.objects[0].fades_beside_cars = 4.0;
        },
        &[(0, 47)],
    ),
    (
        "inside a car",
        |s| {
            s.cars = vec![Car {
                centre: [0.0, 0.0, 30.0],
                half: [1.0; 3],
                degrees: 0.0,
            }];
            s.objects[0].gone_beside_cars = 1.0;
        },
        &[],
    ),
    (
        "thinned out",
        |s| {
            s.objects[0].levels[0].density = 499;
            s.objects[0].instances[0].density = 500;
        },
        &[],
    ),
    (
        "just not thinned out",
        |s| {
            s.objects[0].levels[0].density = 500;
            s.objects[0].instances[0].density = 500;
        },
        &[(0, 63)],
    ),
    (
        "scaled to nothing",
        |s| s.objects[0].instances[0].scale = [0.0; 3],
        &[],
    ),
    (
        "scaled up into the view",
        |s| {
            s.objects = vec![cube_at([-40.0, 0.0, 30.0])];
            s.objects[0].instances[0].scale = [12.0, 1.0, 1.0];
        },
        &[(0, 63)],
    ),
    (
        "turned a quarter into the view",
        |s| {
            s.objects = vec![cube_at([-40.0, 0.0, 30.0])];
            s.objects[0].instances[0].scale = [1.0, 1.0, 12.0];
            // half the square root of two, a quarter turn around the height
            let turn = std::f32::consts::FRAC_1_SQRT_2;
            s.objects[0].instances[0].turn = [0.0, turn, 0.0, turn];
        },
        &[(0, 63)],
    ),
];

#[test]
fn everything_but_the_depth_follows_the_game_s_rules() {
    let culling = Culling::new(CULLING);
    let mut wrong = Vec::new();
    for &(name, change, expected) in OTHER_CASES {
        let mut scene = Scene::new(&[], vec![cube_at([0.0, 0.0, 30.0])]);
        change(&mut scene);
        let kept: Vec<_> = culling
            .run(&scene)
            .kept
            .iter()
            .map(|kept| (kept.level, kept.shown))
            .collect();
        if kept != expected {
            wrong.push(format!("{name}: {kept:?} and not {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "answered wrong: {wrong:#?}");
}

/// A window shrunk to nothing gives the camera a view of garbage, and the
/// frame before may have had one.
#[test]
fn a_view_of_garbage_ends_and_keeps_no_more_than_there_is() {
    let culling = Culling::new(CULLING);
    for garbage in [f32::NAN, f32::INFINITY, f32::MAX, 0.0] {
        let views = [
            Camera {
                shifted_pixels: garbage,
                ..AT_ORIGIN
            },
            Camera {
                at: [garbage; 3],
                ..AT_ORIGIN
            },
            Camera {
                degrees: garbage,
                ..AT_ORIGIN
            },
        ];
        for view in views {
            for (now, before) in [(view, AT_ORIGIN), (AT_ORIGIN, view), (view, view)] {
                let mut object = Object::plain(thing(-2.0, 30.0));
                object.instances = vec![STANDING; 200];
                let mut scene = Scene::new(&[wall(10.0)], vec![object]);
                scene.now = now;
                scene.before = before;
                // the software card gives up after 30 s, which fails the run
                assert!(culling.run(&scene).kept.len() <= 200);
            }
        }
    }
}

#[test]
fn many_instances_land_in_their_own_places_and_are_counted() {
    // every third one stands out of the view
    let seen = |instance: usize| !instance.is_multiple_of(3);
    let many = |count: usize| Object {
        levels: coarser_from(28.0, 4.0),
        facing: 0x53,
        instances: (0..count)
            .map(|instance| Instance {
                at: [if seen(instance) { 0.0 } else { 500.0 }, 0.0, 30.0],
                ..STANDING
            })
            .collect(),
        ..cube_at([0.0; 3])
    };
    let scene = Scene::new(&[], vec![many(150), many(1), many(64), many(200)]);
    let answer = Culling::new(CULLING).run(&scene);

    let mut expected = Vec::new();
    for (object, count) in [150, 1, 64, 200].into_iter().enumerate() {
        for (level, shown, facing) in [(0, 31, 3), (1, 63, 5)] {
            expected.extend((0..count).filter(|&one| seen(one)).map(|instance| Kept {
                object,
                level,
                instance,
                shown,
                facing,
            }));
        }
    }
    assert_eq!(answer.kept, expected);
    let each = u32::try_from(expected.len() / 2).unwrap();
    let mut counters = vec![0; 24];
    counters[12 + 3] = each * 2;
    counters[12 + 4] = each;
    counters[12 + 5] = each;
    assert_eq!(answer.counters, counters);
}

/// What is left of a file's FNV-1a digest once the one recorded for it is
/// taken off, zero where the file is the recorded one. Prints the line that
/// belongs in `culling.digests` for the file as it is.
#[expect(
    clippy::print_stdout,
    reason = "a failing test shows the lines the record needs"
)]
fn digest((name, bytes): (&str, &[u8])) -> u64 {
    let digest = bytes.iter().fold(0xCBF2_9CE4_8422_2325, |digest, &byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    });
    println!("{name} {digest:016x}");
    let recorded = include_str!("../../culling.digests")
        .lines()
        .find_map(|line| line.strip_prefix(name))
        .and_then(|digest| u64::from_str_radix(digest.trim(), 16).ok())
        .expect("culling.digests names the file");
    digest ^ recorded
}

/// Fails where the source was changed and not compiled again. After a
/// compile, the two lines this prints go into `culling.digests`.
#[test]
fn the_compiled_shader_belongs_to_its_source() {
    // git may have written the source with Windows line ends
    let plain_ends = include_str!("../../culling.hlsl").replace("\r\n", "\n");
    let source = ("culling.hlsl", plain_ends.as_bytes());
    let compiled = ("culling.dxil", CULLING);
    assert_eq!((digest(source), digest(compiled)), (0, 0));
}
