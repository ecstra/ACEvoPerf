//! What a pipeline is called, by all it is made of, so that the same one has
//! the same name the next time the game starts. The description is a row of
//! parts one behind the other, and some of them point elsewhere.
//!
//! The root signature is known by a pointer alone, which says nothing in
//! another run, so it is no part of the name. Direct3D itself compares it as
//! it loads a pipeline and refuses one that differs.

use std::ffi::{CStr, c_char};
use std::ptr;

use acevo_core::package::fnv1a64;

/// The parts that take more than reading their numbers, by Direct3D's own.
const ROOT_SIGNATURE: u32 = 0;
const STREAM_OUTPUT: u32 = 7;
const BLEND: u32 = 8;
const CORNERS: u32 = 12;
const COLOURS: u32 = 15;
const CACHED: u32 = 19;
const VIEWS: u32 = 22;

/// How many words one stream of corners is told in, its name first.
const CORNER_WORDS: usize = 4;

/// The most streams of corners or views a description has. Direct3D takes 32
/// and 4.
const MOST: u32 = 32;

/// Where a signed program has its checksum.
const CHECKSUM_AT: usize = 4;

/// How many numbers of 32 bits a part has that is nothing but numbers.
fn numbers(kind: u32) -> Option<usize> {
    Some(match kind {
        BLEND => 82,
        // the mask of the samples, how a strip is cut, the shape, the format
        // of the depth, the cards and the flags
        9 | 13 | 14 | 16 | 18 | 20 => 1,
        // how triangles become pixels, in the first way and the two since
        10 | 27 => 11,
        28 => 10,
        // the test of the depth, in the first way and the two since
        11 => 13,
        21 => 14,
        26 => 15,
        COLOURS => 9,
        // the samples of a pixel
        17 => 2,
        _ => return None,
    })
}

/// Which bits of a part's number mean something. Where it ends in numbers of
/// a byte each, what fills it up is whatever stood there before.
fn meant(kind: u32, number: usize) -> u32 {
    match (kind, number) {
        // the mask of the colours at the end of each picture's ten
        (BLEND, 2..) if number % 10 == 1 => 0xFF,
        // the two masks of the stencil, once for both sides or for each
        (11 | 21, 4) | (26, 8 | 13) => 0xFFFF,
        _ => u32::MAX,
    }
}

/// The name of the pipeline a row of parts makes, or nothing for one that has
/// a part the mod does not know.
///
/// # Safety
///
/// The row is one Direct3D makes a pipeline from, so what it points to is
/// alive.
pub(super) unsafe fn of(row: &[u64]) -> Option<u64> {
    let mut told = Vec::new();
    let mut rest = row;
    // each part takes the word of its kind at least, so this comes to an end
    while let [first, behind @ ..] = rest {
        let kind = low(*first);
        told.extend(kind.to_le_bytes());
        rest = match kind {
            ROOT_SIGNATURE => behind.get(1..)?,
            // the programs, with those of mesh shaders
            1..=6 | 24 | 25 => {
                let [at, length, behind @ ..] = behind else {
                    return None;
                };
                told.extend(length.to_le_bytes());
                if *length != 0 {
                    // SAFETY: as the caller's contract says, so many bytes of a program are there.
                    told.extend(unsafe { checksum(*at, *length) }?);
                }
                behind
            }
            // the game writes corners back nowhere and brings no finished
            // pipeline of its own
            STREAM_OUTPUT => nothing(behind, 4)?,
            CACHED => nothing(behind, 2)?,
            CORNERS => {
                let [at, many, behind @ ..] = behind else {
                    return None;
                };
                // SAFETY: as the caller's contract says.
                let streams = unsafe { all::<[u64; CORNER_WORDS]>(*at, low(*many)) }?;
                told.extend(low(*many).to_le_bytes());
                for [name, numbers @ ..] in streams {
                    // SAFETY: as above, and each stream starts with the pointer to its name.
                    told.extend(unsafe { text(*name) }?.to_bytes_with_nul());
                    told.extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
                }
                behind
            }
            VIEWS => {
                let [many, at, flags, behind @ ..] = behind else {
                    return None;
                };
                // SAFETY: as the caller's contract says.
                let places = unsafe { all::<[u32; 2]>(*at, low(*many)) }?;
                told.extend(low(*many).to_le_bytes());
                told.extend(low(*flags).to_le_bytes());
                told.extend(places.as_flattened().iter().flat_map(|at| at.to_le_bytes()));
                behind
            }
            _ => {
                let many = numbers(kind)?;
                // the first stands beside the kind, in the same word, and the
                // others two in each word behind it
                let (others, behind) = behind.split_at_checked(many / 2)?;
                let own: Vec<u32> = [low(first >> 32)]
                    .into_iter()
                    .chain(others.iter().flat_map(|&word| [low(word), low(word >> 32)]))
                    .take(many)
                    .enumerate()
                    .map(|(number, own)| own & meant(kind, number))
                    .collect();
                let own = if kind == COLOURS {
                    colours(&own)?
                } else {
                    &own
                };
                told.extend(own.iter().flat_map(|number| number.to_le_bytes()));
                behind
            }
        };
    }
    (!told.is_empty()).then(|| fnv1a64(told))
}

/// The lower half of a word.
fn low(word: u64) -> u32 {
    let [a, b, c, d, ..] = word.to_le_bytes();
    u32::from_le_bytes([a, b, c, d])
}

/// What follows a part of so many words, where all of them are nought.
fn nothing(row: &[u64], words: usize) -> Option<&[u64]> {
    let (own, behind) = row.split_at_checked(words)?;
    own.iter().all(|&word| word == 0).then_some(behind)
}

/// The formats of the pictures drawn into, of which the last number says how
/// many are in use.
fn colours(numbers: &[u32]) -> Option<&[u32]> {
    let (many, formats) = numbers.split_last()?;
    formats.get(..usize::try_from(*many).ok()?)
}

/// # Safety
///
/// So many bytes of a program are there.
unsafe fn checksum(at: u64, length: u64) -> Option<[u8; 16]> {
    let at = usize::try_from(at).ok().filter(|&at| at != 0)?;
    let end = CHECKSUM_AT + size_of::<[u8; 16]>();
    if usize::try_from(length).ok()? < end {
        return None;
    }
    let from = ptr::with_exposed_provenance::<[u8; 16]>(at + CHECKSUM_AT);
    // SAFETY: as the caller's contract says, and the program is long enough. Bytes have no alignment.
    Some(unsafe { from.read() })
}

/// So many of these from there on, or nothing where there is no place or too
/// many.
///
/// # Safety
///
/// Where there is a place, so many live there.
unsafe fn all<'a, T>(at: u64, many: u32) -> Option<&'a [T]> {
    if many == 0 {
        return Some(&[]);
    }
    let from = ptr::with_exposed_provenance::<T>(usize::try_from(at).ok()?);
    if from.is_null() || !from.is_aligned() || many > MOST {
        return None;
    }
    // SAFETY: as the caller's contract says, and the place is aligned.
    Some(unsafe { std::slice::from_raw_parts(from, usize::try_from(many).ok()?) })
}

/// # Safety
///
/// Where there is a place, a name that ends with a nought lives there.
unsafe fn text<'a>(at: u64) -> Option<&'a CStr> {
    let from = ptr::with_exposed_provenance::<c_char>(usize::try_from(at).ok()?);
    if from.is_null() {
        return None;
    }
    // SAFETY: as the caller's contract says.
    Some(unsafe { CStr::from_ptr(from) })
}

#[cfg(test)]
mod tests {
    use super::super::sample::{Row, at};
    use super::*;

    /// A program as far as its name goes, a checksum with four bytes in front.
    fn program(checksum: u8) -> Vec<u8> {
        let mut program = vec![0; 40];
        program[4..20].fill(checksum);
        program
    }

    fn name(row: &Row) -> Option<u64> {
        // SAFETY: each test's row points to what lives for as long as the test.
        unsafe { of(&row.0) }
    }

    /// One with each kind of part that is nothing but numbers, all of them 1.
    fn plain() -> Row {
        [8, 9, 10, 11, 13, 14, 15, 16, 17, 18, 20, 21, 26, 27, 28]
            .into_iter()
            .fold(Row::default(), |row, kind| {
                row.small(kind, &vec![1; numbers(kind).unwrap()])
            })
    }

    #[test]
    fn the_same_parts_have_the_same_name_wherever_they_lie() {
        let (first, second) = (program(7), program(7));
        let row = |program: &[u8]| {
            plain()
                .large(0, &[at(&raw const program)])
                .program(1, program)
        };
        let own = name(&row(&first));
        assert!(own.is_some());
        assert_eq!(own, name(&row(&second)));
    }

    #[test]
    fn another_program_is_another_name() {
        let first = program(7);
        let own = name(&Row::default().program(1, &first));
        for (kind, other) in [
            (1, program(8)),
            // the same checksum on a longer one
            (1, [program(7), vec![0]].concat()),
            // the same program for the pixels
            (2, program(7)),
        ] {
            assert_ne!(name(&Row::default().program(kind, &other)), own);
        }
        let mut last = program(7);
        last[19] = 8;
        assert_ne!(name(&Row::default().program(1, &last)), own);
        // what stands behind the checksum is in it already
        let mut behind = program(7);
        behind[20] = 8;
        assert_eq!(name(&Row::default().program(1, &behind)), own);
    }

    #[test]
    fn a_kind_of_program_that_is_not_there_is_part_of_the_name() {
        let own = program(7);
        let without = Row::default().program(1, &own);
        let empty = Row::default().program(1, &own).program(2, &[]);
        assert!(name(&empty).is_some());
        assert_ne!(name(&empty), name(&without));
        // one that is too short for a checksum is none
        assert_eq!(name(&Row::default().program(1, &own[..19])), None);
        assert!(name(&Row::default().program(1, &own[..20])).is_some());
    }

    #[test]
    fn every_number_of_every_part_is_in_the_name() {
        for kind in [8, 9, 10, 11, 13, 14, 16, 17, 18, 20, 21, 26, 27, 28] {
            let many = numbers(kind).unwrap();
            let own = name(&Row::default().small(kind, &vec![1; many]));
            assert!(own.is_some(), "{kind}");
            for number in 0..many {
                let mut other = vec![1; many];
                other[number] = 2;
                assert_ne!(
                    name(&Row::default().small(kind, &other)),
                    own,
                    "{number} of {kind}"
                );
            }
        }
    }

    /// Those beside the ones that end in bytes among them.
    #[test]
    fn a_number_counts_to_its_highest_bit() {
        for (kind, number) in [
            (8, 1),
            (8, 10),
            (8, 12),
            (8, 80),
            (11, 3),
            (11, 5),
            (21, 13),
            (26, 4),
            (26, 9),
        ] {
            let mut numbers = vec![1; numbers(kind).unwrap()];
            let own = name(&Row::default().small(kind, &numbers));
            numbers[number] |= 1 << 31;
            assert_ne!(
                name(&Row::default().small(kind, &numbers)),
                own,
                "{number} of {kind}"
            );
        }
    }

    #[test]
    fn the_same_numbers_in_another_part_are_another_name() {
        let own = name(&Row::default().small(10, &[1; 11]));
        assert_ne!(name(&Row::default().small(27, &[1; 11])), own);
    }

    /// What fills up a part's last bytes is whatever stood there before.
    #[test]
    fn bytes_that_mean_nothing_change_no_name() {
        for (kind, number, bits) in [
            (8, 11, 0xFF),
            (8, 81, 0xFF),
            (11, 4, 0xFFFF),
            (21, 4, 0xFFFF),
            (26, 8, 0xFFFF),
            (26, 13, 0xFFFF),
        ] {
            let mut numbers = vec![1; numbers(kind).unwrap()];
            let own = name(&Row::default().small(kind, &numbers));
            numbers[number] |= !bits;
            assert_eq!(name(&Row::default().small(kind, &numbers)), own, "{kind}");
            numbers[number] ^= (bits >> 1) + 1;
            assert_ne!(name(&Row::default().small(kind, &numbers)), own, "{kind}");
        }
        // nor what stands between a part's end and the next one's start
        let mut row = Row::default().small(17, &[4, 0]).small(9, &[1]);
        let own = name(&row);
        row.0[1] |= 0xFFFF_FFFF << 32;
        assert_eq!(name(&row), own);
    }

    #[test]
    fn only_the_colours_in_use_are_in_the_name() {
        let row = |formats: [u32; 8], many| {
            let mut numbers = formats.to_vec();
            numbers.push(many);
            name(&Row::default().small(15, &numbers))
        };
        let own = row([1, 2, 3, 0, 0, 0, 0, 0], 2);
        assert!(own.is_some());
        assert_eq!(row([1, 2, 9, 9, 9, 9, 9, 9], 2), own);
        assert_ne!(row([1, 3, 3, 0, 0, 0, 0, 0], 2), own);
        assert_ne!(row([1, 2, 3, 0, 0, 0, 0, 0], 3), own);
        // more than there can be
        assert_eq!(row([1; 8], 9), None);
        assert!(row([1; 8], 8).is_some());
    }

    #[test]
    fn the_streams_of_corners_are_in_the_name() {
        let (first, same, other) = (c"NORMAL".to_owned(), c"NORMAL".to_owned(), c"COLOR");
        let row = |streams: &[[u64; 4]]| {
            let many = u64::try_from(streams.len()).unwrap();
            // what stands behind the number of them means nothing
            name(&Row::default().large(12, &[at(streams.as_ptr()), many | 7 << 32]))
        };
        let own = row(&[[at(first.as_ptr()), 1, 2, 3]]);
        assert!(own.is_some());
        assert_eq!(row(&[[at(same.as_ptr()), 1, 2, 3]]), own);
        for streams in [
            vec![[at(other.as_ptr()), 1, 2, 3]],
            vec![[at(first.as_ptr()), 9, 2, 3]],
            vec![[at(first.as_ptr()), 1, 9, 3]],
            vec![[at(first.as_ptr()), 1, 2, 9]],
            vec![[at(first.as_ptr()), 1, 2, 3]; 2],
            vec![],
        ] {
            let other = row(&streams);
            assert!(other.is_some());
            assert_ne!(other, own);
        }
        // more than Direct3D takes, a name that is none and no place at all
        assert!(row(&[[at(first.as_ptr()), 1, 2, 3]; 32]).is_some());
        assert_eq!(row(&[[at(first.as_ptr()), 1, 2, 3]; 33]), None);
        assert_eq!(row(&[[0, 1, 2, 3]]), None);
        assert_eq!(name(&Row::default().large(12, &[0, 1])), None);
        assert!(name(&Row::default().large(12, &[0, 0])).is_some());
    }

    #[test]
    fn the_views_of_a_headset_are_in_the_name() {
        let row = |places: &[[u32; 2]], flags| {
            let many = u64::try_from(places.len()).unwrap();
            name(&Row::default().large(22, &[many, at(places.as_ptr()), flags]))
        };
        let own = row(&[[0, 0], [1, 0]], 0);
        assert!(own.is_some());
        assert_eq!(row(&[[0, 0], [1, 0]], 0), own);
        assert_ne!(row(&[[0, 0], [2, 0]], 0), own);
        assert_ne!(row(&[[0, 0]], 0), own);
        assert_ne!(row(&[[0, 0], [1, 0]], 1), own);
    }

    #[test]
    fn a_part_the_mod_does_not_know_has_no_name() {
        // a kind no Direct3D has
        assert_eq!(name(&plain().small(99, &[0])), None);
        // corners that are written back, by their number and by their buffers'
        assert_eq!(name(&plain().large(7, &[0, 1, 0, 0])), None);
        assert_eq!(name(&plain().large(7, &[0, 0, 0, 1])), None);
        assert!(name(&plain().large(7, &[0, 0, 0, 0])).is_some());
        // a pipeline out of a file of the game's own
        assert_eq!(name(&plain().large(19, &[0, 1])), None);
        assert!(name(&plain().large(19, &[0, 0])).is_some());
        // one that is cut off
        let mut cut = plain().small(10, &[1; 11]);
        cut.0.pop();
        assert_eq!(name(&cut), None);
        // and none at all
        assert_eq!(name(&Row::default()), None);
    }

    #[test]
    fn a_part_that_means_nothing_does_not_hide_the_next() {
        for row in [
            Row::default().large(0, &[1]),
            Row::default().large(7, &[0; 4]),
            Row::default().large(12, &[0; 2]),
            Row::default().large(19, &[0; 2]),
            Row::default().large(22, &[0; 3]),
            Row::default().program(1, &[]),
        ] {
            let with = |flags| {
                name(&Row(
                    [row.0.clone(), Row::default().small(20, &[flags]).0].concat()
                ))
            };
            assert!(with(1).is_some());
            assert_ne!(with(1), with(2));
        }
    }
}
