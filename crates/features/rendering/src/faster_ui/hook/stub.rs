//! What stands in the place of the engine's loops over a list of rules and of
//! its setting an empty text, and the way back into its own functions.

use engine::patch::code::{call, jump, near_jump, rel32};

use crate::faster_ui::places::{ELEMENT_CHILD_COUNT, LOOP_LEN};

/// The list, its end and what the engine knows, handed to the mod.
const HANDS: [u8; 10] = [
    0x48, 0x89, 0xD9, // mov rcx,rbx
    0x48, 0x89, 0xFA, // mov rdx,rdi
    0x4C, 0x8D, 0x45, 0xD7, // lea r8,[rbp-29h]
];

/// Fills the rest of the loop, one instruction that does nothing.
const FILL: [u8; 6] = [0x66, 0x0F, 0x1F, 0x44, 0x00, 0x00];

/// The bytes for a loop at `site`, which go through its whole list with one
/// call of `target`, where that lies within reach. The engine goes on right
/// behind it, as after its last rule, and needs neither end of the list any
/// more.
pub(super) fn loop_call(site: usize, target: usize) -> Option<[u8; LOOP_LEN]> {
    let call = call(site.checked_add(HANDS.len())?, target)?;
    [&HANDS[..], &call, &FILL].concat().try_into().ok()
}

/// The engine's own function, whose first instructions `start` gave way to a
/// jump. They run here, and it goes on at `behind`.
pub(super) fn own(start: &[u8], behind: usize) -> Vec<u8> {
    [start, &jump(behind)].concat()
}

/// How long `keep_empty` is.
pub(super) const KEEP_EMPTY_LEN: usize = 45;

/// Whether the engine sets an empty text, for a cave at `cave`. It goes `on`
/// to do so where the element has something in it, and `past` it where there
/// is a text to set or where nothing lies in the element, which `kept`
/// counts. None where one of them is out of reach.
pub(super) fn keep_empty(cave: usize, on: usize, past: usize, kept: usize) -> Option<Vec<u8>> {
    let mut code = vec![0x45, 0x84, 0xE4]; // test r12b,r12b
    not_equal(&mut code, cave, past)?;
    code.extend([0x49, 0x8B, 0x4F, 0x10]); // mov rcx,[r15+10h]
    code.extend([0x83, 0xB9]); // cmp dword ptr [rcx+0C0h],0
    code.extend(u32::try_from(ELEMENT_CHILD_COUNT).ok()?.to_le_bytes());
    code.push(0);
    not_equal(&mut code, cave, on)?;
    code.extend([0x48, 0xB8]); // mov rax, imm64
    code.extend(kept.to_le_bytes());
    code.extend([0xF0, 0x48, 0xFF, 0x00]); // lock inc qword ptr [rax]
    code.extend(near_jump(cave.checked_add(code.len())?, past)?);
    Some(code)
}

/// Adds `jne` to `target` to the code that goes to `cave`.
fn not_equal(code: &mut Vec<u8>, cave: usize, target: usize) -> Option<()> {
    let behind = cave.checked_add(code.len())?.checked_add(6)?;
    code.extend([0x0F, 0x85]);
    code.extend(rel32(behind, target)?.to_le_bytes());
    Some(())
}

#[cfg(test)]
mod tests {
    use engine::patch::code::call_target;

    use super::*;

    #[test]
    fn an_empty_text_s_code_goes_on_or_past() {
        let (cave, on, past) = (0x7FF0_0000_0000, 0x7FF0_0100_0000, 0x7FF0_0200_0000);
        let code = keep_empty(cave, on, past, 0x1122_3344_5566).unwrap();
        assert_eq!(code.len(), KEEP_EMPTY_LEN);
        let to = |at: usize| {
            let distance = i32::from_le_bytes(code[at..at + 4].try_into().unwrap());
            cave + at + 4 + usize::try_from(distance).unwrap()
        };
        assert_eq!(code[..5], [0x45, 0x84, 0xE4, 0x0F, 0x85]);
        assert_eq!(to(5), past);
        assert_eq!(code[9..15], [0x49, 0x8B, 0x4F, 0x10, 0x83, 0xB9]);
        assert_eq!(code[15..22], [0xC0, 0, 0, 0, 0, 0x0F, 0x85]);
        assert_eq!(to(22), on);
        assert_eq!(code[26..28], [0x48, 0xB8]);
        assert_eq!(code[28..36], 0x1122_3344_5566_usize.to_le_bytes());
        assert_eq!(code[36..41], [0xF0, 0x48, 0xFF, 0x00, 0xE9]);
        assert_eq!(to(41), past);
    }

    #[test]
    fn an_empty_text_out_of_reach_gives_no_code() {
        let near = 0x7FF0_0000_0000;
        assert_eq!(keep_empty(near, 0x1000, near, 0), None);
        assert_eq!(keep_empty(near, near, 0x1000, 0), None);
        assert_eq!(keep_empty(usize::MAX, near, near, 0), None);
    }

    #[test]
    fn a_loop_s_code_calls_the_mod_once() {
        let site = 0x7FF0_0000_1000;
        let code = loop_call(site, 0x7FEF_F000_0000).unwrap();
        assert_eq!(code[..10], HANDS);
        let called = call_target(site + 10, code[10..15].try_into().unwrap());
        assert_eq!(called, Some(0x7FEF_F000_0000));
        assert_eq!(code[15..], FILL);
    }

    #[test]
    fn a_target_out_of_reach_gives_no_code() {
        assert_eq!(loop_call(0x7FF0_0000_1000, 0x1000), None);
        assert_eq!(loop_call(usize::MAX, 0x1000), None);
    }

    #[test]
    fn the_engine_s_own_function_starts_as_it_did() {
        let code = own(&[1, 2, 3], 0x1122_3344);
        assert_eq!(code[..3], [1, 2, 3]);
        assert_eq!(code[3..], jump(0x1122_3344));
    }
}
