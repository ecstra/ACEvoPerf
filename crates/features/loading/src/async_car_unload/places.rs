//! Where the game gives back what most of a car's going takes, its
//! animations and a chain of small blocks of each of its materials.

use base::game_build::Version;

pub struct Places {
    /// The end of what a car's animations belong to. It lets go of the thing
    /// they move and then of the row of them, `lea rcx,[rsi+18h]` and the
    /// call to `row` through `row_way`, a jump.
    pub animations: usize,
    pub animations_bytes: [u8; 85],
    /// Where in it that call stands.
    pub call_at: usize,
    pub row_way: usize,
    pub row_way_bytes: [u8; 5],
    /// Letting go of a row of shared pointers, which takes the row in `rcx`,
    /// its start, its end and the end of its memory, and leaves it empty.
    pub row: usize,
    pub row_bytes: [u8; 94],
    /// In the end of a material, giving back its chain of blocks, whose head
    /// lies in the material. The head has the first block and the last, and
    /// each block starts with the next one. It closes the chain with a nought
    /// and then gives back each block and the head.
    pub chain: usize,
    pub chain_bytes: [u8; 71],
    /// Where in it the head is in `rcx`, and from where on all gives way.
    pub chain_at: usize,
    /// Giving back memory, which takes its address and its length, through
    /// `free_way`, a jump.
    pub free_way: usize,
    pub free_way_bytes: [u8; 5],
    pub free: usize,
    pub free_bytes: [u8; 5],
}

/// The length of a block and of the head of a chain.
pub const BLOCK_LEN: usize = 0x20;

/// In the head of a chain, the last block. A block, and the head too, starts
/// with the next one.
pub const HEAD_LAST: usize = 8;

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }

    /// Every run of bytes, as `Image::check` takes them.
    pub fn runs(&self) -> [(usize, &[u8]); 6] {
        [
            (self.animations, &self.animations_bytes),
            (self.row_way, &self.row_way_bytes),
            (self.row, &self.row_bytes),
            (self.chain, &self.chain_bytes),
            (self.free_way, &self.free_way_bytes),
            (self.free, &self.free_bytes),
        ]
    }
}

static V0_10_2: Places = Places {
    animations: 0xDC_3370,
    animations_bytes: [
        0x48, 0x89, 0x5C, 0x24, 0x10, 0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x59, 0x38, 0x48,
        0x8B, 0xF1, 0x48, 0x85, 0xDB, 0x74, 0x36, 0x48, 0x89, 0x7C, 0x24, 0x30, 0xBF, 0xFF, 0xFF,
        0xFF, 0xFF, 0x8B, 0xC7, 0xF0, 0x0F, 0xC1, 0x43, 0x08, 0x83, 0xF8, 0x01, 0x75, 0x1B, 0x48,
        0x8B, 0x03, 0x48, 0x8B, 0xCB, 0xFF, 0x10, 0xF0, 0x0F, 0xC1, 0x7B, 0x0C, 0x83, 0xFF, 0x01,
        0x75, 0x09, 0x48, 0x8B, 0x03, 0x48, 0x8B, 0xCB, 0xFF, 0x50, 0x08, 0x48, 0x8B, 0x7C, 0x24,
        0x30, //
        0x48, 0x8D, 0x4E, 0x18, // lea rcx,[rsi+18h]
        0xE8, 0xED, 0x22, 0x2B, 0xFF, // the row of them
    ],
    call_at: 80,
    row_way: 0x7_56B2,
    row_way_bytes: [0xE9, 0x09, 0xCA, 0x93, 0x00],
    row: 0x9B_20C0,
    row_bytes: [
        0x40, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x8B, 0xD9, //
        0x48, 0x8B, 0x09, // mov rcx,[rcx], the start
        0x48, 0x85, 0xC9, 0x74, 0x4D, // none where it is empty
        0x48, 0x8B, 0x53, 0x08, // mov rdx,[rbx+8], the end
        0x4C, 0x8B, 0xC3, 0xE8, 0x91, 0xAA, 0x7C, 0xFF, // each of them
        0x48, 0x8B, 0x0B, 0x48, 0x8B, 0x53, 0x10, // mov rdx,[rbx+10h]
        0x48, 0x2B, 0xD1, 0x48, 0x83, 0xE2, 0xF0, 0x48, 0x81, 0xFA, 0x00, 0x10, 0x00, 0x00, 0x72,
        0x18, 0x48, 0x8B, 0x41, 0xF8, 0x48, 0x83, 0xC2, 0x27, 0x48, 0x2B, 0xC8, 0x48, 0x83, 0xE9,
        0x08, 0x48, 0x83, 0xF9, 0x1F, 0x77, 0x1B, 0x48, 0x8B, 0xC8, //
        0xE8, 0x50, 0x28, 0x7A, 0xFF, // their memory
        0x33, 0xC0, 0x48, 0x89, 0x03, 0x48, 0x89, 0x43, 0x08, 0x48, 0x89, 0x43, 0x10,
    ],
    chain: 0x209_422F,
    chain_bytes: [
        0x48, 0x8B, 0x8F, 0xF0, 0x02, 0x00, 0x00, // mov rcx,[rdi+2F0h], the head
        0x48, 0x8B, 0x41, 0x08, // mov rax,[rcx+8], the last
        0x48, 0xC7, 0x00, 0x00, 0x00, 0x00, 0x00, // mov qword ptr [rax],0
        0x48, 0x8B, 0x09, 0x48, 0x85, 0xC9, 0x74, 0x1C, // the first, where there is one
        0x0F, 0x1F, 0x80, 0x00, 0x00, 0x00, 0x00, //
        0x48, 0x8B, 0x19, // mov rbx,[rcx], the next
        0xBA, 0x20, 0x00, 0x00, 0x00, 0xE8, 0x04, 0x07, 0x0C, 0xFE, // gives it back
        0x48, 0x8B, 0xCB, 0x48, 0x85, 0xDB, 0x75, 0xEB, //
        0xBA, 0x20, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x8F, 0xF0, 0x02, 0x00, 0x00, //
        0xE8, 0xEB, 0x06, 0x0C, 0xFE, // and the head
    ],
    chain_at: 7,
    free_way: 0x15_4961,
    free_way_bytes: [0xE9, 0x46, 0xEA, 0xFE, 0x02],
    free: 0x314_33AC,
    free_bytes: [0xE9, 0x40, 0x1B, 0x02, 0xFD],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::rel32;

    use super::*;

    /// Whether the call or the jump, five bytes that start so far into a run,
    /// goes to `target`.
    fn goes_to(run: usize, bytes: &[u8], at: usize, target: usize) -> bool {
        let distance = i32::from_le_bytes(bytes[at + 1..at + 5].try_into().unwrap());
        matches!(bytes[at], 0xE8 | 0xE9) && rel32(run + at + 5, target) == Some(distance)
    }

    #[test]
    fn each_goes_on_to_the_next() {
        for car in Version::ALL.into_iter().filter_map(Places::of) {
            let row = goes_to(
                car.animations,
                &car.animations_bytes,
                car.call_at,
                car.row_way,
            );
            assert!(row);
            assert_eq!(car.call_at + 5, car.animations_bytes.len());
            assert!(goes_to(car.row_way, &car.row_way_bytes, 0, car.row));
            assert!(goes_to(car.row, &car.row_bytes, 76, car.free_way));
            for at in [41, 66] {
                assert!(goes_to(car.chain, &car.chain_bytes, at, car.free_way));
            }
            assert!(goes_to(car.free_way, &car.free_way_bytes, 0, car.free));
        }
    }

    #[test]
    fn the_bytes_name_the_places_in_a_chain() {
        for car in Version::ALL.into_iter().filter_map(Places::of) {
            let bytes = &car.chain_bytes;
            assert_eq!(usize::from(bytes[car.chain_at + 3]), HEAD_LAST);
            for length in [37, 55] {
                assert_eq!(usize::from(bytes[length]), BLOCK_LEN);
            }
            // both read the head from the same place, the first right before all that gives way
            assert_eq!(bytes[..car.chain_at], bytes[59..66]);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
