//! The list of textures and buffers a shader finds by their number. As its
//! renderer starts the game fills it with empty entries, in a copy of its own
//! first and from there in the list the card reads. When a texture is deleted
//! its number is given back and its entry left standing.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// Giving one number back, with `layout::STREAMING_ENTRIES` of the
    /// streaming object into `rcx` and the number into `rdx`.
    pub give_back: CallSpot,
    /// Writing one empty entry into the game's copy as the renderer starts,
    /// with the copy into `rcx`, the card into `rdx`, the number into `r8d`
    /// and `EMPTY_ENTRY_KIND` into `r9d`.
    pub empty: CallSpot,
    /// Handing entries on to the card, with the streaming object into `rcx`,
    /// the first number into `edx` and how many into `r8d`.
    pub hand_on: CallSpot,
}

/// The kind of thing an empty entry stands for, `D3D12_SRV_DIMENSION_TEXTURE2D`.
pub const EMPTY_ENTRY_KIND: u32 = 4;

/// In the streaming object, the pointer to the card and the game's copy of
/// the list of entries. Read on 0.10.2.
pub const STREAMING_CARD: usize = 0x00;
pub const STREAMING_ENTRIES_COPY: usize = 0x300;

/// In the numbers of textures and buffers, which lie in the streaming object
/// at `layout::STREAMING_ENTRIES` and start with the first number, a `u32`,
/// how many there are, a `u64`. Read on 0.10.2.
pub const ENTRIES_COUNT: usize = 0x08;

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
    give_back: CallSpot {
        run: 0x1EA_3C90,
        bytes: &[
            0x48, 0x63, 0x13, // movsxd rdx,dword ptr [rbx], the number
            0x48, 0x8D, 0x8D, 0xC8, 0xA9, 0x00, 0x00, // lea rcx,[rbp+0A9C8h]
            0xE8, 0x69, 0x51, 0x26, 0xFE, // call
        ],
        call_at: 10,
        thunk: 0x10_8E08,
    },
    empty: CallSpot {
        run: 0x1E9_0A90,
        bytes: &[
            0x44, 0x8B, 0x86, 0xC8, 0xA9, 0x00, 0x00, // mov r8d,[rsi+0A9C8h], the first
            0x44, 0x03, 0xC7, // add r8d,edi
            0x41, 0xB9, 0x04, 0x00, 0x00, 0x00, // mov r9d,4
            0x48, 0x8B, 0x16, // mov rdx,[rsi], the card
            0x48, 0x8D, 0x8E, 0x00, 0x03, 0x00, 0x00, // lea rcx,[rsi+300h], the copy
            0xE8, 0xE0, 0x06, 0x2C, 0xFE, // call
            0xFF, 0xC7, // inc edi
            0x48, 0x8B, 0x8E, 0xD0, 0xA9, 0x00, 0x00, // mov rcx,[rsi+0A9D0h], how many
        ],
        call_at: 26,
        thunk: 0x15_118F,
    },
    hand_on: CallSpot {
        run: 0x1E9_0AC0,
        bytes: &[
            0x44, 0x8B, 0xC1, // mov r8d,ecx, how many
            0x8B, 0x96, 0xC8, 0xA9, 0x00, 0x00, // mov edx,[rsi+0A9C8h], the first
            0x48, 0x8B, 0xCE, // mov rcx,rsi
            0xE8, 0x43, 0x43, 0x24, 0xFE, // call
        ],
        call_at: 12,
        thunk: 0xD_4E14,
    },
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;
    use game::layout::STREAMING_ENTRIES;

    use super::*;

    #[test]
    fn the_bytes_of_the_texture_entries_name_the_places_the_mod_uses() {
        for entries in Version::ALL.into_iter().filter_map(Places::of) {
            for spot in [&entries.give_back, &entries.empty, &entries.hand_on] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            let numbers = STREAMING_ENTRIES;
            assert_eq!(displacement(entries.give_back.bytes, 6), Some(numbers));
            let empty = entries.empty.bytes;
            assert_eq!(displacement(empty, 3), Some(numbers));
            assert_eq!(empty[12..16], EMPTY_ENTRY_KIND.to_le_bytes());
            assert_eq!(displacement(empty, 22), Some(STREAMING_ENTRIES_COPY));
            assert_eq!(displacement(empty, 36), Some(numbers + ENTRIES_COUNT));
            assert_eq!(displacement(entries.hand_on.bytes, 5), Some(numbers));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
