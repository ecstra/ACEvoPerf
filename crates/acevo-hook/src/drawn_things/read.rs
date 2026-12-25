//! Reads a list of things to draw and how full the frame's upload buffer is,
//! laid out as the game keeps them.

use acevo_sys::game::layout;

use crate::process::{read_counts, read_memory, read_pointer, read_words};

/// The most things or places a list is read for, far above what the game
/// has in one.
const MOST: usize = 0x1_0000;

/// One thing of a list, as the game is about to hand it to the card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    /// Where its mesh lies in the game's memory, one for each detail step.
    pub mesh: usize,
    pub detail: u32,
    /// Where it is in the world, in metres, the second value the height.
    pub place: [f32; 3],
    /// Where the game says it was in the last frame.
    pub last: [f32; 3],
}

/// The things of the list at `list`, or nothing where it does not read as
/// one.
pub(super) fn things(list: usize) -> Option<Vec<Thing>> {
    let things = vector(list, layout::LIST_THINGS, layout::THING_BYTES)?;
    let places = vector(list, layout::LIST_PLACES, layout::PLACE_BYTES)?;
    let (things, _) = things.as_chunks::<{ layout::THING_BYTES }>();
    things
        .iter()
        .map(|thing| {
            let number = u32::from_le_bytes(field(thing, layout::THING_PLACE)?);
            let start = usize::try_from(number)
                .ok()?
                .checked_mul(layout::PLACE_BYTES)?;
            let place = places.get(start..)?;
            Some(Thing {
                mesh: usize::from_le_bytes(field(thing, layout::THING_MESH)?),
                detail: u32::from_le_bytes(field(thing, layout::THING_DETAIL)?),
                place: point(place, layout::PLACE_ROW)?,
                last: point(place, layout::PLACE_LAST + layout::PLACE_ROW)?,
            })
        })
        .collect()
}

/// The bytes of one of a list's vectors, whose entries take `each` bytes.
fn vector(list: usize, at: usize, each: usize) -> Option<Vec<u8>> {
    let [start, end] = read_words(list.checked_add(at)?)?;
    let bytes = usize::try_from(end.checked_sub(start)?).ok()?;
    if !bytes.is_multiple_of(each) || bytes / each > MOST {
        return None;
    }
    let mut read = vec![0; bytes];
    (bytes == 0 || read_memory(usize::try_from(start).ok()?, &mut read)).then_some(read)
}

fn field<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..)?.first_chunk().copied()
}

fn point(bytes: &[u8], at: usize) -> Option<[f32; 3]> {
    let [x, y, z] = [0, 4, 8].map(|more| field(bytes, at + more).map(f32::from_le_bytes));
    Some([x?, y?, z?])
}

/// How many bytes of the upload buffer the frame under way uses are taken.
pub(super) fn taken(streaming: usize) -> Option<u64> {
    let count = read_pointer(streaming.checked_add(layout::UPLOAD_COUNT)?)?;
    let [count] = read_counts(count)?;
    let turn = usize::from(count % 2 == 1) * size_of::<usize>();
    let buffer = read_pointer(streaming.checked_add(layout::UPLOAD_BUFFERS + turn)?)?;
    let [taken] = read_words(buffer.checked_add(layout::UPLOAD_TAKEN)?)?;
    Some(taken)
}

/// How long the box of a mesh is in each direction, in metres.
pub fn size(mesh: usize) -> Option<[f32; 3]> {
    let mut bytes = [0; 24];
    if !read_memory(mesh.checked_add(layout::MESH_BOX)?, &mut bytes) {
        return None;
    }
    let (low, high) = (point(&bytes, 0)?, point(&bytes, 12)?);
    let [x, y, z] = [0, 1, 2].map(|axis| Some(high.get(axis)? - low.get(axis)?));
    Some([x?, y?, z?])
}

/// Where the first of some instances stands, whose bytes start at `from`.
pub(super) fn first_instance(from: usize) -> Option<[f32; 3]> {
    let mut bytes = [0; 12];
    read_memory(from, &mut bytes)
        .then(|| point(&bytes, 0))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put<const N: usize>(buffer: &mut [u8], at: usize, bytes: [u8; N]) {
        buffer[at..at + N].copy_from_slice(&bytes);
    }

    fn address(bytes: &[u8]) -> usize {
        bytes.as_ptr().addr()
    }

    fn put_point(buffer: &mut [u8], at: usize, point: [f32; 3]) {
        for (axis, value) in point.into_iter().enumerate() {
            put(buffer, at + axis * 4, value.to_le_bytes());
        }
    }

    /// A list laid out as the game's, with these things and places.
    struct Laid {
        list: Vec<u8>,
        things: Vec<u8>,
        _places: Vec<u8>,
    }

    impl Laid {
        fn new(things: &[(usize, u32, u32)], places: &[([f32; 3], [f32; 3])]) -> Laid {
            let mut laid = vec![0; things.len() * layout::THING_BYTES];
            for (&(mesh, place, detail), thing) in
                things.iter().zip(laid.chunks_mut(layout::THING_BYTES))
            {
                put(thing, layout::THING_MESH, mesh.to_le_bytes());
                put(thing, layout::THING_PLACE, place.to_le_bytes());
                put(thing, layout::THING_DETAIL, detail.to_le_bytes());
            }
            let mut held = vec![0; places.len() * layout::PLACE_BYTES];
            for (&(now, last), place) in places.iter().zip(held.chunks_mut(layout::PLACE_BYTES)) {
                put_point(place, layout::PLACE_ROW, now);
                put_point(place, layout::PLACE_LAST + layout::PLACE_ROW, last);
            }
            let mut list = vec![0; layout::LIST_PLACES + 16];
            for (at, bytes) in [(layout::LIST_THINGS, &laid), (layout::LIST_PLACES, &held)] {
                put(&mut list, at, address(bytes).to_le_bytes());
                put(
                    &mut list,
                    at + 8,
                    (address(bytes) + bytes.len()).to_le_bytes(),
                );
            }
            Laid {
                list,
                things: laid,
                _places: held,
            }
        }

        fn read(&self) -> Option<Vec<Thing>> {
            things(address(&self.list))
        }
    }

    const PLACES: [([f32; 3], [f32; 3]); 2] = [
        ([1.0, 2.0, 3.0], [1.5, 2.5, 3.5]),
        ([4045.8, 571.8, 4791.1], [4045.2, 571.7, 4790.9]),
    ];

    #[test]
    fn each_thing_comes_with_the_place_its_number_names() {
        let laid = Laid::new(&[(0xA0, 1, 2), (0xB0, 0, 0), (0xC0, 1, 1)], &PLACES);
        let thing = |mesh, place: usize, detail| Thing {
            mesh,
            detail,
            place: PLACES[place].0,
            last: PLACES[place].1,
        };
        assert_eq!(
            laid.read().unwrap(),
            [thing(0xA0, 1, 2), thing(0xB0, 0, 0), thing(0xC0, 1, 1)]
        );
        assert_eq!(Laid::new(&[], &[]).read(), Some(Vec::new()));
    }

    #[test]
    fn a_list_that_is_none_is_not_read() {
        // a thing whose place the list does not have
        assert_eq!(Laid::new(&[(0xA0, 2, 0)], &PLACES).read(), None);
        // an end before the start, between two things, and too far away
        for end in [-1_isize, 60, 0x80_0000] {
            let mut laid = Laid::new(&[(0xA0, 0, 0)], &PLACES);
            let end = address(&laid.things).wrapping_add_signed(end);
            put(&mut laid.list, 8, end.to_le_bytes());
            assert_eq!(laid.read(), None);
        }
        assert_eq!(things(0), None);
        assert_eq!(things(usize::MAX), None);
    }

    #[test]
    fn a_vector_is_read_up_to_the_most_entries() {
        let held = vec![7_u8; 2 * MOST + 2];
        for (each, entries, read) in [
            (1, MOST, true),
            (1, MOST + 1, false),
            (2, MOST, true),
            (2, MOST + 1, false),
        ] {
            let bytes = each * entries;
            let ends = [address(&held), address(&held) + bytes];
            let found = vector(ends.as_ptr().addr(), 0, each);
            assert_eq!(
                found.map(|found| found.len()),
                read.then_some(bytes),
                "{entries} of {each} bytes"
            );
        }
    }

    #[test]
    fn the_buffer_the_count_of_frames_picks_says_what_is_taken() {
        let buffers: Vec<Vec<u8>> = [700_u64, 9]
            .into_iter()
            .map(|taken| {
                let mut buffer = vec![0; layout::UPLOAD_TAKEN + 8];
                put(&mut buffer, layout::UPLOAD_TAKEN, taken.to_le_bytes());
                buffer
            })
            .collect();
        for (count, bytes) in [(0_u32, 700), (1, 9), (2, 700), (12_345, 9)] {
            let counter = count.to_le_bytes();
            let mut streaming = vec![0; layout::UPLOAD_COUNT + 8];
            put(
                &mut streaming,
                layout::UPLOAD_COUNT,
                address(&counter).to_le_bytes(),
            );
            for (turn, buffer) in buffers.iter().enumerate() {
                let at = layout::UPLOAD_BUFFERS + turn * 8;
                put(&mut streaming, at, address(buffer).to_le_bytes());
            }
            assert_eq!(taken(address(&streaming)), Some(bytes), "frame {count}");
        }
        assert_eq!(taken(0), None);
    }

    #[test]
    fn a_mesh_s_box_and_an_instance_s_place_are_read() {
        let mut mesh = vec![0; layout::MESH_BOX + 24];
        put_point(&mut mesh, layout::MESH_BOX, [-1.0, 0.0, -2.5]);
        put_point(&mut mesh, layout::MESH_BOX + 12, [1.0, 1.5, 2.0]);
        assert_eq!(size(address(&mesh)), Some([2.0, 1.5, 4.5]));
        assert_eq!(size(0), None);

        let mut instance = vec![0; layout::INSTANCE_BYTES];
        put_point(&mut instance, 0, [7.0, 8.0, 9.0]);
        assert_eq!(first_instance(address(&instance)), Some([7.0, 8.0, 9.0]));
        assert_eq!(first_instance(0), None);
    }
}
