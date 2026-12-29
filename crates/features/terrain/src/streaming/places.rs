//! Where the game asks for each tile of the ground whether its detail is
//! loaded, and how it gets from a texture to the card's own.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The asking, with the heights of the tile's square into `rcx`. The
    /// answer is the finest level loaded, in `eax`.
    pub ask: CallSpot,
    /// Storing the tile's place among those of its level a few steps before,
    /// `mov [rbp+..],r15d`, `mov eax,[rbp-70h]`, `mov [rbp+..],eax`, so its x
    /// is in `r15d` and its z in `[rbp-70h]` at the asking too.
    pub place: usize,
    pub place_bytes: [u8; 16],
    /// Turning the tile's level into the one the asking has to reach,
    /// `mov ecx,r14d`, `not ecx`, `add eax,ecx`, so it is in `r14d`.
    pub level: usize,
    pub level_bytes: [u8; 7],
    /// Taking a texture's memory out of it, `mov rax,[r13+60h]`,
    /// `mov [rbp],rax`.
    pub memory: usize,
    pub memory_bytes: [u8; 8],
    /// Taking the card's texture out of that for the call that maps its
    /// blocks, `mov rdx,[rbp+67h]`, `mov rdx,[rdx+10h]`, `call r10`.
    pub card_texture: usize,
    pub card_texture_bytes: [u8; 11],
}

/// In a streamed texture, the pointer to its memory, and in that the
/// pointer to the card's own texture, an `ID3D12Resource`.
pub const TEXTURE_MEMORY: usize = 0x60;
pub const MEMORY_RESOURCE: usize = 0x10;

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
    ask: CallSpot {
        run: 0xC9_FB8B,
        bytes: &[
            0x89, 0x44, 0x24, 0x58, // mov [rsp+58h],eax, the level to reach
            0x49, 0x8B, 0x4D, 0x28, // mov rcx,[r13+28h], the heights
            0xE8, 0xC7, 0x9C, 0x44, 0xFF, // call
            0x89, 0x85, 0x40, 0x01, 0x00, 0x00, // mov [rbp+140h],eax
        ],
        call_at: 8,
        thunk: 0xE_985F,
    },
    place: 0xC9_FB0D,
    place_bytes: [
        0x44, 0x89, 0xBD, 0xA0, 0x02, 0x00, 0x00, 0x8B, 0x45, 0x90, 0x89, 0x85, 0xA4, 0x02, 0x00,
        0x00,
    ],
    level: 0xC9_FB62,
    level_bytes: [0x41, 0x8B, 0xCE, 0xF7, 0xD1, 0x03, 0xC1],
    memory: 0x1EA_79D3,
    memory_bytes: [0x49, 0x8B, 0x45, 0x60, 0x48, 0x89, 0x45, 0x00],
    card_texture: 0x208_3C76,
    card_texture_bytes: [
        0x48, 0x8B, 0x55, 0x67, 0x48, 0x8B, 0x52, 0x10, 0x41, 0xFF, 0xD2,
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bytes_of_the_ground_s_detail_name_the_places_the_mod_reads() {
        for detail in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(detail.ask.goes_to(), Some(detail.ask.thunk));
            // the tile's z, 0x70 bytes before rbp
            assert_eq!(detail.place_bytes[7..10], [0x8B, 0x45, 0x90]);
            assert_eq!(0x90_u8.cast_signed(), -0x70);
            // the place and the level are taken just before the asking
            assert!(detail.place < detail.level && detail.level < detail.ask.run);
            assert_eq!(usize::from(detail.memory_bytes[3]), TEXTURE_MEMORY);
            let resource = detail.card_texture_bytes[7];
            assert_eq!(usize::from(resource), MEMORY_RESOURCE);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
