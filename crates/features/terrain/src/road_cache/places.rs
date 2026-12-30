//! Where the game drops the finer shapes of a model that no view wants. The
//! pass over all models comes there once a shape was not wanted for as long as
//! the game waits, which is not at all as the camera jumps.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The pass's call, with the model into `rcx` and the step it is to have
    /// left into `edx`.
    pub drop: CallSpot,
    /// The jump that stands at that call's thunk, and how the function behind
    /// it begins.
    pub thunk_bytes: [u8; 5],
    pub function: usize,
    pub function_bytes: &'static [u8],
    /// Where the game picks how far off a model shows how much detail, its
    /// reading of what kind the model is, `mov eax,[rdx+..]`, and the kind
    /// that has a setting of its own for roads, `cmp eax,..`.
    pub kind: (usize, &'static [u8]),
    pub road: (usize, &'static [u8]),
}

/// In a model what kind it is, a `u32`, and the kind of a piece of road.
pub const KIND: usize = 0x30;
pub const ROAD: u32 = 6;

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
    drop: CallSpot {
        run: 0x218_3E47,
        bytes: &[
            0x48, 0x3B, 0xD0, // cmp rdx,rax
            0x7C, 0x19, // jl
            0x8B, 0xD3, // mov edx,ebx
            0xE8, 0x36, 0x08, 0x00, 0xFE, // call
            0x49, 0xC7, 0x47, 0x30, 0x00, 0x00, 0x00, 0x00, // mov qword ptr [r15+30h],0
        ],
        call_at: 7,
        thunk: 0x18_4689,
    },
    thunk_bytes: [0xE9, 0x12, 0xB9, 0xF5, 0x01],
    function: 0x20D_FFA0,
    function_bytes: &[
        0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
        0x89, 0x54, 0x24, 0x10, // mov [rsp+10h],edx
        0x55, // push rbp
        0x56, // push rsi
        0x57, // push rdi
        0x41, 0x54, // push r12
        0x41, 0x55, // push r13
        0x41, 0x56, // push r14
        0x41, 0x57, // push r15
        0x48, 0x83, 0xEC, 0x30, // sub rsp,30h
        0x8B, 0xDA, // mov ebx,edx
        0x48, 0x8B, 0xF9, // mov rdi,rcx
    ],
    kind: (0x212_A762, &[0x8B, 0x42, 0x30]),
    road: (
        0x212_A7A0,
        &[
            0x83, 0xF8, 0x06, // cmp eax,6
            0x75, 0x09, // jne
            0xC4, 0x41, 0x3A, 0x59, 0x86, 0x78, 0x0B, 0x00,
            0x00, // vmulss xmm8,xmm8,[r14+0B78h]
        ],
    ),
};

#[cfg(test)]
mod tests {
    use engine::patch::code::jump_target;

    use super::*;

    #[test]
    fn the_bytes_name_the_call_and_the_kind_of_a_road() {
        for roads in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(roads.drop.goes_to(), Some(roads.drop.thunk));
            let function = jump_target(roads.drop.thunk, &roads.thunk_bytes);
            assert_eq!(function, Some(roads.function));
            assert_eq!(usize::from(roads.kind.1[2]), KIND);
            assert_eq!(u32::from(roads.road.1[2]), ROAD);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
