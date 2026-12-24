//! The ground's materials, read from the game's own objects. Everything goes
//! through the process's memory functions, so a wrong guess reads nothing
//! instead of faulting.

use acevo_sys::game::layout;

use crate::process::{read_counts, read_memory, read_words};

/// More materials than any ground has, so a list that reads wrong ends.
const MOST: usize = 64;

/// The size of one entry in the lists below, two pointers.
const PAIR: usize = 16;

/// One material of the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundMaterial {
    /// The numbers of its textures in the order the shader has them, colour,
    /// normal, roughness, metalness, reflectance, occlusion, detail mask and
    /// satellite view, -1 for none.
    pub textures: [i32; 8],
    /// What its values are on the card, which tells one material from
    /// another.
    pub owner: usize,
    /// Where its values lie in the memory all materials share, all ones where
    /// they have no room there, and their length.
    pub at: u64,
    pub bytes: u64,
}

/// The materials of the ground at `ground`, or nothing where the memory does
/// not read as the mod knows it. One that cannot be read is left out as a
/// whole ground, since the place in the list is a material's name.
pub(super) fn materials(ground: usize) -> Option<Vec<GroundMaterial>> {
    let list = pairs(ground.checked_add(layout::GROUND_MATERIALS)?)?;
    list.into_iter().map(material).collect()
}

/// The ground's own values at `values`, which hold the table that leads to
/// its materials' and name no texture themselves.
pub(super) fn own(values: usize) -> Option<GroundMaterial> {
    let Values { bytes, owner, .. } = Values::read(values)?;
    let [at] = read_words(owner.checked_add(layout::ON_CARD_AT)?)?;
    Some(GroundMaterial {
        textures: EMPTY.textures,
        owner,
        at,
        bytes: u64::from(bytes),
    })
}

/// The first pointer of each pair in the list whose start and end lie at
/// `at`.
fn pairs(at: usize) -> Option<Vec<usize>> {
    let [start, end] = read_words(at)?.map(|address| usize::try_from(address).ok());
    let (start, end) = start.zip(end)?;
    let count = end.checked_sub(start)?.checked_div(PAIR)?;
    if count > MOST {
        return None;
    }
    let mut list = vec![[0_u8; PAIR]; count];
    if !read_memory(start, list.as_flattened_mut()) {
        return None;
    }
    list.iter()
        .map(|pair| pair.first_chunk().copied().map(usize::from_le_bytes))
        .collect()
}

/// Stands for a place in the ground's list the game leaves empty, which it
/// draws with no material.
const EMPTY: GroundMaterial = GroundMaterial {
    textures: [-1; 8],
    owner: 0,
    at: u64::MAX,
    bytes: 0,
};

fn material(material: usize) -> Option<GroundMaterial> {
    if material == 0 {
        return Some(EMPTY);
    }
    let values = pairs(material.checked_add(layout::MATERIAL_VALUES)?)?
        .into_iter()
        .filter_map(Values::read)
        .find(|values| values.place == layout::GROUND_MATERIAL_PLACE)?;
    let Values {
        bytes, copy, owner, ..
    } = values;
    let textures = read_counts(copy.checked_add(layout::GROUND_MATERIAL_TEXTURES)?)?
        .map(|number: u32| i32::from_le_bytes(number.to_le_bytes()));
    let [at] = read_words(owner.checked_add(layout::ON_CARD_AT)?)?;
    Some(GroundMaterial {
        textures,
        owner,
        at,
        bytes: u64::from(bytes),
    })
}

/// A material's values for one place in the shader.
struct Values {
    bytes: u32,
    place: u32,
    /// The game's own copy of them.
    copy: usize,
    /// What they are on the card.
    owner: usize,
}

impl Values {
    /// Reads the object at `values` in one go, its length and place and the
    /// two pointers after them.
    fn read(values: usize) -> Option<Values> {
        let [numbers, copy, owner] = read_words(values.checked_add(layout::VALUES_LENGTH)?)?;
        let [b0, b1, b2, b3, p0, p1, p2, p3] = numbers.to_le_bytes();
        Some(Values {
            bytes: u32::from_le_bytes([b0, b1, b2, b3]),
            place: u32::from_le_bytes([p0, p1, p2, p3]),
            copy: usize::try_from(copy).ok()?,
            owner: usize::try_from(owner).ok()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Memory laid out as the game's, each piece kept alive for the read.
    #[derive(Default)]
    struct Laid {
        pieces: Vec<Vec<u64>>,
    }

    impl Laid {
        /// Lays `(at, word)` pairs out in a piece of its own and answers its
        /// address.
        fn piece(&mut self, words: &[(usize, u64)]) -> usize {
            let length = words.iter().map(|(at, _)| at / 8 + 1).max().unwrap_or(1);
            let mut piece = vec![0_u64; length];
            for &(at, word) in words {
                assert_eq!(at % 8, 0);
                piece[at / 8] = word;
            }
            let address = piece.as_ptr().addr();
            self.pieces.push(piece);
            address
        }

        /// A list of pairs of pointers, and the object whose list it is.
        fn listed(&mut self, at: usize, firsts: &[usize]) -> usize {
            let pairs: Vec<_> = firsts
                .iter()
                .enumerate()
                .flat_map(|(index, &first)| [(index * 16, word(first)), (index * 16 + 8, 7)])
                .collect();
            let start = self.piece(&pairs);
            let end = start + firsts.len() * 16;
            self.piece(&[(at, word(start)), (at + 8, word(end))])
        }

        /// The values for one place in the shader.
        fn values(&mut self, place: u32, bytes: u32, first: u32, at: u64) -> (usize, usize) {
            let number = |index: u32| u64::from(first + index);
            let two = |low: u32| number(low) | (number(low + 1) << 32);
            let start = layout::GROUND_MATERIAL_TEXTURES;
            let copy = self.piece(&[
                (start, two(0)),
                (start + 8, two(2)),
                (start + 16, two(4)),
                (start + 24, number(6) | (u64::from(u32::MAX) << 32)),
            ]);
            let owner = self.piece(&[(layout::ON_CARD_AT, at)]);
            let values = self.piece(&[
                (
                    layout::VALUES_LENGTH,
                    u64::from(bytes) | (u64::from(place) << 32),
                ),
                (layout::VALUES_COPY, word(copy)),
                (layout::VALUES_ON_CARD, word(owner)),
            ]);
            (values, owner)
        }
    }

    fn word(address: usize) -> u64 {
        u64::try_from(address).unwrap()
    }

    #[test]
    fn every_material_comes_with_its_textures_and_its_place_on_the_card() {
        let mut laid = Laid::default();
        let mut firsts = Vec::new();
        let mut expected = Vec::new();
        for (first, at) in [(1000, 0x1_0000), (2000, u64::MAX)] {
            // the values for the vertices come first and are not the ones meant
            let (other, _) = laid.values(5, 256, 9000, 0x9_0000);
            let (values, owner) = laid.values(4, 320, first, at);
            firsts.push(laid.listed(layout::MATERIAL_VALUES, &[other, values]));
            let first = i32::try_from(first).unwrap();
            expected.push(GroundMaterial {
                textures: [
                    first,
                    first + 1,
                    first + 2,
                    first + 3,
                    first + 4,
                    first + 5,
                    first + 6,
                    -1,
                ],
                owner,
                at,
                bytes: 320,
            });
        }
        let ground = laid.listed(layout::GROUND_MATERIALS, &firsts);
        assert_eq!(materials(ground), Some(expected));
    }

    #[test]
    fn the_ground_s_own_values_come_with_their_place_and_no_texture() {
        let mut laid = Laid::default();
        let (values, owner) = laid.values(5, 832, 1000, 0x18_6000);
        assert_eq!(
            own(values),
            Some(GroundMaterial {
                textures: [-1; 8],
                owner,
                at: 0x18_6000,
                bytes: 832
            })
        );
        assert_eq!(own(0), None);
    }

    #[test]
    fn a_ground_with_no_material_reads_as_none() {
        let mut laid = Laid::default();
        let ground = laid.listed(layout::GROUND_MATERIALS, &[]);
        assert_eq!(materials(ground), Some(Vec::new()));
    }

    #[test]
    fn a_place_the_game_leaves_empty_keeps_the_others_names() {
        let mut laid = Laid::default();
        let (values, owner) = laid.values(4, 320, 1000, 0);
        let material = laid.listed(layout::MATERIAL_VALUES, &[values]);
        let ground = laid.listed(layout::GROUND_MATERIALS, &[0, material]);
        let read = materials(ground).unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(
            read[0],
            GroundMaterial {
                textures: [-1; 8],
                owner: 0,
                at: u64::MAX,
                bytes: 0
            }
        );
        assert_eq!(read[1].owner, owner);
    }

    #[test]
    fn what_does_not_read_as_the_game_s_reads_as_nothing() {
        let mut laid = Laid::default();
        // a material with no values for the pixels
        let (other, _) = laid.values(5, 256, 9000, 0);
        let material = laid.listed(layout::MATERIAL_VALUES, &[other]);
        let ground = laid.listed(layout::GROUND_MATERIALS, &[material]);
        assert_eq!(materials(ground), None);
        // a list that ends before it starts, and one longer than any ground's
        let at = layout::GROUND_MATERIALS;
        let backwards = laid.piece(&[(at, 0x2000), (at + 8, 0x1000)]);
        assert_eq!(materials(backwards), None);
        let long = laid.listed(at, &[material; MOST + 1]);
        assert_eq!(materials(long), None);
        // no memory at all
        assert_eq!(materials(0), None);
    }

    #[test]
    fn as_many_materials_as_the_table_holds_are_read() {
        let mut laid = Laid::default();
        let (values, _) = laid.values(4, 320, 1000, 0);
        let material = laid.listed(layout::MATERIAL_VALUES, &[values]);
        let ground = laid.listed(layout::GROUND_MATERIALS, &[material; MOST]);
        assert_eq!(
            materials(ground).map(|materials| materials.len()),
            Some(MOST)
        );
    }
}
