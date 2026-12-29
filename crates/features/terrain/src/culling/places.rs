//! Where the game places the ground's tiles and decides how they are culled.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The handing over of the lists of tiles, made once a frame. The builder
    /// is in `rcx`, one in `xmm1`, and on the stack from `[rsp+20h]` lie the
    /// tiles' count, their places, and a pointer each to the rotations, the
    /// scales, a list left out, and the marks, 16 bits a tile with its detail
    /// level in the low eight.
    pub hand_over: CallSpot,
    /// `cmp dword ptr [rdi+30h],5`, `je`, which keeps the ground out of the
    /// test for hidden things.
    pub exemption: usize,
    pub exemption_bytes: [u8; 6],
    /// `mov r8d,1000`, the height of the box every tile is given, in metres
    /// for a scale of one.
    pub box_height: usize,
    pub box_height_bytes: [u8; 6],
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
    hand_over: CallSpot {
        run: 0xCA_13EF,
        bytes: &[
            0x48, 0x8D, 0x85, 0xB0, 0x00, 0x00, 0x00, // lea rax,[rbp+0B0h]
            0x48, 0x89, 0x44, 0x24, 0x48, // mov [rsp+48h],rax, the marks
            0x48, 0x8D, 0x85, 0x00, 0x01, 0x00, 0x00, // lea rax,[rbp+100h]
            0x48, 0x89, 0x44, 0x24, 0x40, // mov [rsp+40h],rax, left out
            0x48, 0x8D, 0x85, 0xE0, 0x01, 0x00, 0x00, // lea rax,[rbp+1E0h]
            0x48, 0x89, 0x44, 0x24, 0x38, // mov [rsp+38h],rax, the scales
            0x48, 0x8D, 0x45, 0xF0, // lea rax,[rbp-10h]
            0x48, 0x89, 0x44, 0x24, 0x30, // mov [rsp+30h],rax, the rotations
            0x48, 0x8B, 0x85, 0xE8, 0x00, 0x00, 0x00, // mov rax,[rbp+0E8h]
            0x48, 0x89, 0x44, 0x24, 0x28, // mov [rsp+28h],rax, the places
            0x89, 0x4C, 0x24, 0x20, // mov [rsp+20h],ecx, the count
            0x4C, 0x8D, 0x8D, 0x40, 0x08, 0x00, 0x00, // lea r9,[rbp+840h]
            0x4C, 0x8D, 0x85, 0xE8, 0x08, 0x00, 0x00, // lea r8,[rbp+8E8h]
            0xC4, 0xC1, 0x78, 0x28, 0xC9, // vmovaps xmm1,xmm9
            0x48, 0x8B, 0xCB, // mov rcx,rbx
            0xE8, 0x96, 0xB1, 0x39, 0xFF, // call
        ],
        call_at: 83,
        thunk: 0x3_C5DD,
    },
    exemption: 0x212_A9D0,
    exemption_bytes: [0x83, 0x7F, 0x30, 0x05, 0x74, 0x09],
    box_height: 0xC7_EE7E,
    box_height_bytes: [0x41, 0xB8, 0xE8, 0x03, 0x00, 0x00],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_s_call_goes_to_its_thunk_and_its_box_is_1000_m_high() {
        for ground in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(ground.hand_over.goes_to(), Some(ground.hand_over.thunk));
            assert_eq!(ground.exemption_bytes[3..5], [5, 0x74]);
            assert_eq!(ground.box_height_bytes[2..], 1000_i32.to_le_bytes());
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
