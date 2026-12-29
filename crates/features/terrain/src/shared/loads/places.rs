//! The loads of the ground's textures, which start with no look at the
//! texture tile pool, and what the texture streamer keeps free of it.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The calls that load a square's heights and its picture. Each takes
    /// the texture, a place for its answer, the loading threads and the level.
    pub loads: [CallSpot; 2],
    /// Where a pass of the streamer takes its margin of 1,024 tiles, with
    /// the streaming object in `rbx` and only `edx` still in use of the
    /// registers a call may change.
    pub margin: usize,
    pub margin_bytes: &'static [u8],
    /// The five bytes among them that load the margin into `ecx`.
    pub margin_load_at: usize,
}

/// In a streamed texture, the pointer to the streaming object.
pub const TEXTURE_STREAMING: usize = 0x50;

/// In a level of a streamed texture, the tiles it and all coarser ones take
/// together.
pub const LEVEL_TILES_SO_FAR: usize = 0x0C;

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
    loads: [
        CallSpot {
            run: 0xCA_1E15,
            bytes: &[
                0x49, 0x8B, 0x44, 0x24, 0x18, // mov rax,[r12+18h]
                0x4C, 0x8B, 0x80, 0xA0, 0x00, 0x00, 0x00, // mov r8,[rax+0A0h]
                0x45, 0x8B, 0x4D, 0x00, // mov r9d,[r13], the level
                0x4D, 0x8B, 0x00, // mov r8,[r8], the loading threads
                0x48, 0x8D, 0x95, 0xC0, 0x06, 0x00, 0x00, // lea rdx,[rbp+6C0h]
                0x48, 0x8B, 0x4B, 0x50, // mov rcx,[rbx+50h], the heights
                0xE8, 0xA0, 0x63, 0x41, 0xFF, // call
            ],
            call_at: 30,
            thunk: 0xB_81D8,
        },
        CallSpot {
            run: 0xCA_1FC7,
            bytes: &[
                0x49, 0x8B, 0x44, 0x24, 0x18, // mov rax,[r12+18h]
                0x4C, 0x8B, 0x80, 0xA0, 0x00, 0x00, 0x00, // mov r8,[rax+0A0h]
                0x45, 0x8B, 0x0F, // mov r9d,[r15], the level
                0x4D, 0x8B, 0x00, // mov r8,[r8], the loading threads
                0x48, 0x8D, 0x95, 0xD0, 0x06, 0x00, 0x00, // lea rdx,[rbp+6D0h]
                0x48, 0x8B, 0x8B, 0x80, 0x00, 0x00, 0x00, // mov rcx,[rbx+80h], the picture
                0xE8, 0xEC, 0x61, 0x41, 0xFF, // call
            ],
            call_at: 32,
            thunk: 0xB_81D8,
        },
    ],
    margin: 0x218_98B9,
    margin_bytes: &[
        0x49, 0x8B, 0x5D, 0x00, // mov rbx,[r13], the streaming object
        0x48, 0x8B, 0xCB, // mov rcx,rbx
        0xE8, 0xAA, 0x7F, 0xE8, 0xFD, // call, the tiles waited for
        0x8B, 0xF8, // mov edi,eax
        0x48, 0x8B, 0xCB, // mov rcx,rbx
        0xE8, 0x24, 0x1A, 0x01, 0xFE, // call, the tiles in use
        0x8D, 0x14, 0x38, // lea edx,[rax+rdi]
        0xB9, 0x00, 0x04, 0x00, 0x00, // mov ecx,400h
        0x41, 0x2B, 0xCC, // sub ecx,r12d
        0x41, 0x2B, 0xCF, // sub ecx,r15d
        0x03, 0xD1, // add edx,ecx
    ],
    margin_load_at: 25,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_s_loads_go_to_one_thunk_and_the_margin_is_1024_tiles() {
        for ground in Version::ALL.into_iter().filter_map(Places::of) {
            let [heights, picture] = &ground.loads;
            assert_eq!(heights.goes_to(), Some(heights.thunk));
            assert_eq!(picture.goes_to(), Some(picture.thunk));
            assert_eq!(heights.thunk, picture.thunk);
            let load = &ground.margin_bytes[ground.margin_load_at..ground.margin_load_at + 5];
            assert_eq!(load[0], 0xB9);
            assert_eq!(load[1..], 1024_i32.to_le_bytes());
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
