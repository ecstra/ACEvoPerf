//! What stands in the place of the engine's loops over a list of rules, and
//! the way back into its own test of a part.

use engine::patch::code::{call, jump};

use crate::faster_ui::places::LOOP_LEN;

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

#[cfg(test)]
mod tests {
    use engine::patch::code::call_target;

    use super::*;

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
