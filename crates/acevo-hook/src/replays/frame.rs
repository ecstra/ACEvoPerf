//! What a step of the platform object knows of its frame, how long it took
//! and the camera the last picture was drawn from, read from the game.

use acevo_sys::game::layout;

use crate::process::{read_memory, read_pointer, write_memory};

/// How many floats the camera's angle and the matrix right behind it take
/// together.
const CAMERA_FLOATS: usize = 17;

/// The camera of a scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The field of view as the game holds it.
    pub angle: f32,
    /// Where it is in the world.
    pub place: [f32; 3],
    /// The way it looks, an arrow of length 1.
    pub ahead: [f32; 3],
}

/// The frame a step belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The seconds the game moves on by.
    pub seconds: Option<f32>,
    /// The camera the frame before was drawn from.
    pub camera: Option<Camera>,
}

impl Frame {
    pub(super) fn read(platform: usize, frame: usize) -> Frame {
        Frame {
            seconds: seconds(frame),
            camera: Camera::read(platform),
        }
    }
}

/// Where the frame's lengths lie.
fn lengths_place(frame: usize) -> Option<usize> {
    read_pointer(read_pointer(frame)?.checked_add(layout::FRAME_SECONDS)?)
}

fn seconds(frame: usize) -> Option<f32> {
    let mut bytes = [0; 4];
    let read = read_memory(lengths_place(frame)?, &mut bytes);
    let seconds = f32::from_le_bytes(bytes);
    (read && seconds.is_finite() && seconds >= 0.0).then_some(seconds)
}

/// Has everything the game does in the rest of the frame take it for one of
/// `wanted` seconds, and answers whether it will. The game's other two
/// lengths keep their share of the first.
pub(super) fn set_seconds(frame: usize, wanted: f32) -> bool {
    let Some(place) = lengths_place(frame) else {
        return false;
    };
    let mut lengths = [[0; 4]; layout::FRAME_LENGTHS];
    if !read_memory(place, lengths.as_flattened_mut()) {
        return false;
    }
    let lengths = lengths.map(f32::from_le_bytes);
    let [first, ..] = lengths;
    // no share can be taken of nothing, nor of a number that is none
    if !first.is_normal() || first.is_sign_negative() {
        return false;
    }
    let lengths = lengths.map(|length| (length / first * wanted).to_le_bytes());
    write_memory(place, lengths.as_flattened())
}

impl Camera {
    fn read(platform: usize) -> Option<Camera> {
        let scene = read_pointer(platform.checked_add(layout::PLATFORM_SCENE)?)?;
        let camera = read_pointer(scene.checked_add(layout::SCENE_CAMERA)?)?;
        let mut floats = [[0; 4]; CAMERA_FLOATS];
        let place = camera.checked_add(layout::CAMERA_ANGLE)?;
        if !read_memory(place, floats.as_flattened_mut()) {
            return None;
        }
        let mut floats = floats.into_iter().map(f32::from_le_bytes);
        let camera = Camera {
            angle: floats.next()?,
            // past the rows of its right and its up
            ahead: three(&mut floats.by_ref().skip(8))?,
            // past the last of the row before
            place: three(&mut floats.by_ref().skip(1))?,
        };
        let numbers = camera.ahead.iter().chain(&camera.place);
        numbers
            .chain([&camera.angle])
            .all(|number| number.is_finite())
            .then_some(camera)
    }
}

fn three(floats: &mut impl Iterator<Item = f32>) -> Option<[f32; 3]> {
    Some([floats.next()?, floats.next()?, floats.next()?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(buffer: &mut [u8], at: usize, bytes: &[u8]) {
        buffer[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn pointer(to: &[u8]) -> [u8; 8] {
        to.as_ptr().addr().to_le_bytes()
    }

    /// A platform object, its scene and the scene's camera, laid out as the
    /// game's.
    struct Laid {
        platform: Vec<u8>,
        scene: Vec<u8>,
        camera: Vec<u8>,
    }

    fn laid(angle: f32, matrix: [f32; 16]) -> Laid {
        let mut camera = vec![0_u8; layout::CAMERA_MATRIX + 64];
        put(&mut camera, layout::CAMERA_ANGLE, &angle.to_le_bytes());
        for (index, value) in matrix.into_iter().enumerate() {
            let at = layout::CAMERA_MATRIX + index * 4;
            put(&mut camera, at, &value.to_le_bytes());
        }
        let mut scene = vec![0_u8; layout::SCENE_CAMERA + 8];
        put(&mut scene, layout::SCENE_CAMERA, &pointer(&camera));
        let mut platform = vec![0_u8; layout::PLATFORM_SCENE + 8];
        put(&mut platform, layout::PLATFORM_SCENE, &pointer(&scene));
        Laid {
            platform,
            scene,
            camera,
        }
    }

    #[rustfmt::skip]
    const MATRIX: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0,
        0.0, 0.8, 0.6, 0.0,
        0.0, -0.6, 0.8, 0.0,
        120.5, 7.25, -300.0, 1.0,
    ];

    #[test]
    fn the_camera_s_place_and_way_are_the_last_two_rows_of_its_matrix() {
        let laid = laid(56.0, MATRIX);
        assert_eq!(
            Camera::read(laid.platform.as_ptr().addr()),
            Some(Camera {
                angle: 56.0,
                place: [120.5, 7.25, -300.0],
                ahead: [0.0, -0.6, 0.8],
            })
        );
    }

    #[test]
    fn a_platform_with_no_scene_or_no_camera_gives_none() {
        let mut no_scene = laid(56.0, MATRIX);
        put(&mut no_scene.platform, layout::PLATFORM_SCENE, &[0; 8]);
        let mut no_camera = laid(56.0, MATRIX);
        put(&mut no_camera.scene, layout::SCENE_CAMERA, &[0; 8]);
        for laid in [&no_scene, &no_camera] {
            assert_eq!(Camera::read(laid.platform.as_ptr().addr()), None);
        }
        assert_eq!(Camera::read(0x1000), None);
    }

    #[test]
    fn a_camera_with_a_number_that_is_none_gives_none() {
        for at in [0, 9, 14] {
            let mut matrix = MATRIX;
            matrix[at] = f32::NAN;
            let laid = laid(56.0, matrix);
            assert_eq!(laid.camera.len(), layout::CAMERA_MATRIX + 64);
            let read = Camera::read(laid.platform.as_ptr().addr());
            assert_eq!(read.is_none(), at > 0, "at {at}");
        }
        let blind = laid(f32::INFINITY, MATRIX);
        assert_eq!(Camera::read(blind.platform.as_ptr().addr()), None);
    }

    /// Sets the length of a frame whose three lengths are given, and answers
    /// what they are afterwards.
    fn set(lengths: [f32; 3], wanted: f32) -> (bool, [f32; 3]) {
        // read and written through their address alone, as the game's are
        let lengths = std::hint::black_box(Box::new(lengths.map(f32::to_le_bytes)));
        let mut times = [0_u8; 16];
        let place = pointer(lengths.as_flattened());
        put(&mut times, layout::FRAME_SECONDS, &place);
        let frame = pointer(&times);
        let is_set = set_seconds(frame.as_ptr().addr(), wanted);
        let mut now = [[0; 4]; 3];
        assert!(read_memory(lengths.as_ptr().addr(), now.as_flattened_mut()));
        (is_set, now.map(f32::from_le_bytes))
    }

    #[test]
    fn a_frame_s_length_is_set_and_the_other_two_keep_their_share() {
        assert_eq!(set([0.02, 0.04, 0.01], 0.5), (true, [0.5, 1.0, 0.25]));
        // a replay that stands still keeps standing
        assert_eq!(set([0.02, 0.02, 0.0], 0.5), (true, [0.5, 0.5, 0.0]));
    }

    #[test]
    fn a_frame_with_no_length_is_left_as_it_is() {
        for first in [0.0, -0.02] {
            let lengths = [first, 0.04, 0.01];
            assert_eq!(set(lengths, 0.5), (false, lengths));
        }
        assert!(!set([f32::NAN, 0.04, 0.01], 0.5).0);
        assert!(!set_seconds(0, 0.5));
    }

    #[test]
    fn a_frame_s_seconds_lie_two_pointers_on() {
        for (given, read) in [
            (0.0125_f32, Some(0.0125)),
            (0.0, Some(0.0)),
            (-1.0, None),
            (f32::NAN, None),
        ] {
            let value = given.to_le_bytes();
            let mut times = [0_u8; 16];
            put(&mut times, layout::FRAME_SECONDS, &pointer(&value));
            let frame = pointer(&times);
            assert_eq!(
                Frame::read(0, frame.as_ptr().addr()),
                Frame {
                    seconds: read,
                    camera: None
                },
                "{given}"
            );
        }
        assert_eq!(Frame::read(0, 0).seconds, None);
    }
}
