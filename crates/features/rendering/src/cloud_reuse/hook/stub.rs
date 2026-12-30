//! What stands in the place of the game's two questions. The camera's goes to
//! the mod, whose answer comes back in the flag the game's own question sets.
//! The fog's asks one thing more and needs nothing of the mod.

use crate::cloud_reuse::places::{CLOUDS_PARTS, VIEW_CHANGED};

/// The length of the camera's code, and where its unwind data and its
/// function table entry start in the cave, on borders of four bytes.
const CODE_LEN: usize = 34;
const UNWIND_AT: usize = 40;
pub(super) const FUNCTION_ENTRY_AT: usize = 48;
pub(super) const CAVE_LEN: usize = 60;

/// The code before the mod's address. The game's function goes on to use
/// `r10`, which a call may change. The call into here leaves the stack eight
/// bytes off a 16 byte border, so one push and 0x20 of room for the mod's
/// function bring it back onto one.
const BEFORE_OURS: [u8; 15] = [
    0x41, 0x52, // push r10
    0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
    0x48, 0x89, 0xF1, // mov rcx,rsi, the fog and the clouds
    0x49, 0x8B, 0x55, 0x00, // mov rdx,[r13], the views
    0x48, 0xB8, // mov rax, imm64
];

/// The code behind it. The game goes on without its 32 frames where the
/// answer is nought.
const BEHIND_OURS: [u8; 11] = [
    0xFF, 0xD0, // call rax
    0x48, 0x83, 0xC4, 0x20, // add rsp,20h
    0x41, 0x5A, // pop r10
    0x85, 0xC0, // test eax,eax
    0xC3, // ret
];

/// `UNWIND_INFO` version 1 with a six byte prologue, the 0x20 of room taken at
/// 6, as `UWOP_ALLOC_SMALL`, and register 10 pushed at 2, as
/// `UWOP_PUSH_NONVOL`.
const UNWIND: [u8; 8] = [0x01, 0x06, 0x02, 0x00, 0x06, 0x32, 0x02, 0xA0];

/// The cave the camera's question goes to, for the mod's function at `ours`,
/// which takes the object of the clouds and the views.
pub(super) fn camera(ours: usize) -> Vec<u8> {
    let mut code = Vec::with_capacity(CAVE_LEN);
    code.extend(BEFORE_OURS);
    code.extend(ours.to_le_bytes());
    code.extend(BEHIND_OURS);
    code.resize(UNWIND_AT, 0xCC);
    code.extend(UNWIND);
    for word in [0, CODE_LEN, UNWIND_AT] {
        code.extend(low_word(word));
    }
    code
}

/// The fog starts anew in a frame that draws all of the clouds, and now in
/// each with which the camera changed too.
pub(super) fn fog() -> Vec<u8> {
    let mut code = vec![0x83, 0xBE]; // cmp dword ptr [rsi+..],1
    code.extend(low_word(CLOUDS_PARTS));
    code.push(1);
    code.extend([0x74, 0x0B]); // je to the end
    code.extend([0x49, 0x8B, 0x45, 0x00]); // mov rax,[r13]
    code.extend([0x80, 0xB8]); // cmp byte ptr [rax+..],1
    code.extend(low_word(VIEW_CHANGED));
    code.push(1);
    code.push(0xC3); // ret
    code
}

/// The four bytes of a number far below what they hold.
fn low_word(number: usize) -> [u8; 4] {
    u32::try_from(number).unwrap_or(0).to_le_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cave_of_the_camera_ends_with_what_a_stack_walk_needs() {
        let cave = camera(0x1122_3344_5566_7788);
        assert_eq!(cave.len(), CAVE_LEN);
        assert_eq!(
            cave[15..23],
            [0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]
        );
        assert_eq!(cave[UNWIND_AT..FUNCTION_ENTRY_AT], UNWIND);
        let word = |at: usize| u32::from_le_bytes(cave[at..at + 4].try_into().unwrap());
        assert_eq!(
            [0, 4, 8].map(|at| word(FUNCTION_ENTRY_AT + at)),
            [0, 34, 40]
        );
        // the return is the last of what the entry covers
        assert_eq!(cave[33], 0xC3);
    }

    #[test]
    fn the_question_of_the_fog_is_the_game_s_with_one_behind_it() {
        let code = fog();
        assert_eq!(
            code[..7],
            [0x83, 0xBE, 0x58, 0x45, 0x00, 0x00, 0x01],
            "the game's own"
        );
        // where it holds the rest is left out
        assert_eq!(code[9 + usize::from(code[8])], 0xC3);
        assert_eq!(code.len(), 21);
    }
}
