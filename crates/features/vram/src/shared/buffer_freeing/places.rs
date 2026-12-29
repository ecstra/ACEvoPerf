//! The game's function that frees a buffer of the card. Every texture and
//! buffer the card is done with goes through it, three frames after the game
//! let go of it. One part of the mod changes the calls that lead here and
//! another the function's start, so both know it by the same bytes.

use base::game_build::Version;

pub struct Places {
    /// The function as it starts, with the object into `rcx`.
    pub function: usize,
    pub bytes: [u8; 28],
    /// How long its first instruction is.
    pub first: usize,
    /// Further in, how many bytes of the card's the object took,
    /// `mov rdi,[rbx+..]`.
    pub size: usize,
    pub size_bytes: [u8; 4],
}

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }
}

static V0_10_2: Places = Places {
    function: 0x206_D000,
    bytes: [
        0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
        0x48, 0x89, 0x74, 0x24, 0x10, // mov [rsp+10h],rsi
        0x57, // push rdi
        0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
        0x48, 0x8B, 0xD9, // mov rbx,rcx
        0x33, 0xF6, // xor esi,esi
        0x48, 0x39, 0x71, 0x10, // cmp [rcx+10h],rsi
        0x74, 0x7B, // je
        0x48, 0x8B, // the start of the next
    ],
    first: 5,
    size: 0x206_D025,
    size_bytes: [0x48, 0x8B, 0x7B, 0x28],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_fits_the_first_instruction_and_the_size_is_read_behind_it() {
        for freeing in Version::ALL.into_iter().filter_map(Places::of) {
            // a jump takes the place of the first instruction whole
            assert_eq!(freeing.first, 5);
            assert!(freeing.size >= freeing.function + freeing.bytes.len());
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
