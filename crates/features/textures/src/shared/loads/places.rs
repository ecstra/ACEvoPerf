//! The texture streamer's question, as a pass comes due, how many loads are
//! open. Unless there are none the pass only drops textures.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The question, asked where the streamer's state is 1, with the pointer
    /// at `layout::STREAMER_JOBS` in `rcx`, and `sete bl` for the answer.
    pub ask: CallSpot,
    /// The jump that stands at the call's thunk.
    pub thunk_bytes: [u8; 5],
    /// Where it goes, the reading of `layout::JOBS_UNFINISHED`.
    pub count: usize,
    pub count_bytes: [u8; 24],
    /// The instruction that sets `STREAMER_EVERY` as the streamer is made,
    /// and what to.
    pub set: usize,
    pub set_bytes: [u8; 10],
    pub every: u32,
    /// The two places that read it, as a pass ends and as one is called off,
    /// each up to where it becomes nanoseconds.
    pub reads: [(usize, &'static [u8]); 2],
    /// The instruction that sets `STREAMER_KEEP` as the streamer is made, and
    /// what to, and where a pass reads it, up to where a time below none
    /// becomes none.
    pub keep_set: usize,
    pub keep_set_bytes: [u8; 10],
    pub keep: u32,
    pub keep_read: (usize, &'static [u8]),
}

/// In the texture streamer, how many milliseconds after the end of a pass the
/// next one comes due. The thread that draws the game's frames alone reads
/// it.
pub const STREAMER_EVERY: usize = 0xE0;

/// In the texture streamer, for how many milliseconds a texture that is no
/// longer granted its place keeps it. Each pass reads it once.
pub const STREAMER_KEEP: usize = 0xF0;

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
        run: 0x218_480A,
        bytes: &[
            0x83, 0x7E, 0x20, 0x01, // cmp dword ptr [rsi+20h],1
            0x0F, 0x85, 0xB6, 0x00, 0x00, 0x00, // jne
            0x48, 0x8B, 0x4E, 0x08, // mov rcx,[rsi+8]
            0xE8, 0x3B, 0x09, 0xFE, 0xFD, // call
            0x85, 0xC0, // test eax,eax
            0x0F, 0x94, 0xC3, // sete bl
        ],
        call_at: 14,
        thunk: 0x16_5158,
    },
    thunk_bytes: [0xE9, 0xB3, 0x2C, 0x94, 0x02],
    count: 0x2AA_7E10,
    count_bytes: [
        0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
        0x48, 0x81, 0xC1, 0x70, 0x01, 0x00, 0x00, // add rcx,170h
        0xE8, 0x9B, 0xC9, 0x6C, 0xFD, // call, which answers rcx
        0x8B, 0x00, // mov eax,[rax]
        0x90, // nop
        0x48, 0x83, 0xC4, 0x28, // add rsp,28h
        0xC3, // ret
    ],
    set: 0x217_8DDE,
    // mov dword ptr [rdi+0E0h],3E8h
    set_bytes: [0xC7, 0x87, 0xE0, 0x00, 0x00, 0x00, 0xE8, 0x03, 0x00, 0x00],
    every: 1_000,
    reads: [
        (
            0x218_1166,
            &[
                0x49, 0x63, 0x9E, 0xE0, 0x00, 0x00, 0x00, // movsxd rbx,[r14+0E0h]
                0x48, 0x8D, 0x4C, 0x24, 0x40, // lea rcx,[rsp+40h]
                0xE8, 0x60, 0x8A, 0xF8, 0xFD, // call the clock
                0x48, 0x69, 0xCB, 0x40, 0x42, 0x0F, 0x00, // imul rcx,rbx,0F4240h
            ],
        ),
        (
            0x218_BA5F,
            &[
                0x48, 0x63, 0x9F, 0xE0, 0x00, 0x00, 0x00, // movsxd rbx,[rdi+0E0h]
                0x48, 0x8D, 0x4C, 0x24, 0x30, // lea rcx,[rsp+30h]
                0xE8, 0x67, 0xE1, 0xF7, 0xFD, // call the clock
                0x48, 0x69, 0xCB, 0x40, 0x42, 0x0F, 0x00, // imul rcx,rbx,0F4240h
            ],
        ),
    ],
    keep_set: 0x217_8E06,
    // mov dword ptr [rdi+0F0h],7D0h
    keep_set_bytes: [0xC7, 0x87, 0xF0, 0x00, 0x00, 0x00, 0xD0, 0x07, 0x00, 0x00],
    keep: 2_000,
    keep_read: (
        0x218_9CF9,
        &[
            0x41, 0x8B, 0x8D, 0xF0, 0x00, 0x00, 0x00, // mov ecx,[r13+0F0h]
            0x41, 0x8B, 0xC6, // mov eax,r14d
            0x85, 0xC9, // test ecx,ecx
            0x0F, 0x4F, 0xC1, // cmovg eax,ecx
        ],
    ),
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};
    use game::layout;

    use super::*;

    /// A number of four bytes in an instruction.
    fn number(bytes: &[u8], at: usize) -> Option<u32> {
        displacement(bytes, at).and_then(|number| u32::try_from(number).ok())
    }

    #[test]
    fn the_bytes_name_the_count_the_mod_answers_for() {
        for loads in Version::ALL.into_iter().filter_map(Places::of) {
            let ask = &loads.ask;
            assert_eq!(ask.goes_to(), Some(ask.thunk));
            assert_eq!(usize::from(ask.bytes[2]), layout::STREAMER_STATE);
            assert_eq!(usize::from(ask.bytes[13]), layout::STREAMER_JOBS);
            let count = jump_target(ask.thunk, &loads.thunk_bytes);
            assert_eq!(count, Some(loads.count));
            let unfinished = displacement(&loads.count_bytes, 7);
            assert_eq!(unfinished, Some(layout::JOBS_UNFINISHED));
        }
    }

    #[test]
    fn the_bytes_name_the_time_between_two_passes() {
        for loads in Version::ALL.into_iter().filter_map(Places::of) {
            // where the game sets it, and the two places that read it
            assert_eq!(displacement(&loads.set_bytes, 2), Some(STREAMER_EVERY));
            assert_eq!(number(&loads.set_bytes, 6), Some(loads.every));
            for (_, bytes) in loads.reads {
                assert_eq!(displacement(bytes, 3), Some(STREAMER_EVERY));
                // it counts in milliseconds, since a million of its clock's steps make one
                assert_eq!(displacement(bytes, 20), Some(1_000_000));
            }
        }
    }

    #[test]
    fn the_bytes_name_the_time_a_texture_keeps_its_place() {
        for loads in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(displacement(&loads.keep_set_bytes, 2), Some(STREAMER_KEEP));
            assert_eq!(number(&loads.keep_set_bytes, 6), Some(loads.keep));
            assert_eq!(displacement(loads.keep_read.1, 3), Some(STREAMER_KEEP));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
