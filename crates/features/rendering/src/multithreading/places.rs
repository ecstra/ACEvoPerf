//! The game shares its work among three groups of threads, made at its start
//! and sized by a fixed rule. The frame loop asks the renderer for the one
//! that draws before it updates the world. While the game loads it starts the
//! groups anew at other sizes by one function.

use base::game_build::Version;
use engine::patch::{CallSpot, Thunk};

pub struct Places {
    /// The loop's asking, with what holds the renderer into `rcx`. The group
    /// comes back in `rax`.
    pub ask: CallSpot,
    /// The jump that stands at that call's thunk, and the function, which
    /// adds the group's place in the renderer, `mov rax,[rcx+68h]`,
    /// `add rax,1020h`.
    pub ask_thunk_bytes: [u8; 5],
    pub ask_function: usize,
    pub ask_function_bytes: [u8; 11],
    /// Ends a group's threads and starts one for each entry of a list, with
    /// the group into `rcx` and the list into `rdx`.
    pub again: Thunk,
    /// In the starting, where the threads stand in the group and the list's
    /// length, `lea r13,[rcx+148h]`, `mov rbx,[rdx+8]`, `sub rbx,[rdx]`,
    /// `sar rbx,3`.
    pub threads: usize,
    pub threads_bytes: [u8; 18],
}

/// In the renderer, the group of threads that draws. In a group, the start and
/// the end of its threads, a handle and a number of 16 bytes each.
pub const RENDERER_DRAW_GROUP: usize = 0x1020;
pub const GROUP_THREADS: usize = 0x148;
pub const GROUP_THREAD_LEN: usize = 0x10;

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
        run: 0x79_EC12,
        bytes: &[
            0x49, 0x8B, 0x8E, 0x88, 0x12, 0x00, 0x00, // mov rcx,[r14+1288h]
            0x48, 0x8B, 0x89, 0x20, 0x04, 0x00, 0x00, // mov rcx,[rcx+420h]
            0xE8, 0xC5, 0x14, 0xA1, 0xFF, // call
            0x48, 0x8B, 0xD8, // mov rbx,rax
        ],
        call_at: 14,
        thunk: 0x1B_00EA,
    },
    ask_thunk_bytes: [0xE9, 0xB1, 0x89, 0xE1, 0x01],
    ask_function: 0x1FC_8AA0,
    ask_function_bytes: [
        0x48, 0x8B, 0x41, 0x68, // mov rax,[rcx+68h]
        0x48, 0x05, 0x20, 0x10, 0x00, 0x00, // add rax,1020h
        0xC3, // ret
    ],
    again: Thunk {
        at: 0xB_A168,
        jump: [0xE9, 0xE3, 0xAC, 0x9D, 0x02],
        function: 0x2A9_4E50,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
            0x57, // push rdi
            0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
            0x48, 0x8B, 0xDA, // mov rbx,rdx
            0x48, 0x8B, 0xF9, // mov rdi,rcx
            0xE8, 0x77, 0xDC, 0x6E, 0xFD, // call, the ending
            0x48, 0x8B, 0xD3, // mov rdx,rbx
            0x48, 0x8B, 0xCF, // mov rcx,rdi
            0x48, 0x8B, 0x5C, 0x24, 0x30, // mov rbx,[rsp+30h]
            0x48, 0x83, 0xC4, 0x20, // add rsp,20h
            0x5F, // pop rdi
            0xE9, 0x98, 0x87, 0x60, 0xFD, // jmp, the starting
        ],
    },
    threads: 0x2A9_56BD,
    threads_bytes: [
        0x4C, 0x8D, 0xA9, 0x48, 0x01, 0x00, 0x00, // lea r13,[rcx+148h]
        0x48, 0x8B, 0x5A, 0x08, // mov rbx,[rdx+8]
        0x48, 0x2B, 0x1A, // sub rbx,[rdx]
        0x48, 0xC1, 0xFB, 0x03, // sar rbx,3
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};

    use super::*;

    #[test]
    fn the_bytes_of_the_drawing_threads_name_the_places_the_mod_reads() {
        for draw in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(draw.ask.goes_to(), Some(draw.ask.thunk));
            let asked = jump_target(draw.ask.thunk, &draw.ask_thunk_bytes);
            assert_eq!(asked, Some(draw.ask_function));
            assert_eq!(draw.again.goes_to(), Some(draw.again.function));
            let group = displacement(&draw.ask_function_bytes, 6);
            assert_eq!(group, Some(RENDERER_DRAW_GROUP));
            assert_eq!(displacement(&draw.threads_bytes, 3), Some(GROUP_THREADS));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
