//! The stub the sorting of the texture streamer's asks goes through. The
//! game's call names the list and the rule to sort by, and the streamer lies
//! in a register the game keeps over it. The stub hands the streamer on in
//! place of the rule, which the mod knows, and jumps into the mod. It
//! touches no stack, so it needs no unwind data.

use crate::patch::code;

/// Hands the streamer on as the fourth argument.
const STREAMER: [u8; 3] = [0x4D, 0x89, 0xE9]; // mov r9, r13

/// The stub that goes on to the mod's sorting at `sort`.
pub(super) fn stub(sort: usize) -> Vec<u8> {
    STREAMER.into_iter().chain(code::jump(sort)).collect()
}

#[cfg(test)]
mod tests {
    use std::arch::asm;

    use super::*;
    use crate::patch::{Cave, Image};

    /// Tells every argument apart in one number.
    extern "system" fn sort(first: usize, last: usize, count: usize, streamer: usize) -> usize {
        first * 1_000_000 + last * 10_000 + count * 100 + streamer
    }

    #[test]
    fn the_list_and_the_streamer_reach_the_mod() {
        let ours = sort as extern "system" fn(usize, usize, usize, usize) -> usize;
        let code = stub(ours as usize);
        let cave = Cave::reserve(Image::main().unwrap(), code.len()).unwrap();
        cave.fill(&code).unwrap();
        let answered: usize;
        // SAFETY: the stub jumps to a function of the ABI's own, and the stack is on a 16 byte boundary with shadow space before the call.
        unsafe {
            asm!(
                "mov r12, rsp",
                "and rsp, -16",
                "sub rsp, 0x20",
                "call {cave}",
                "mov rsp, r12",
                cave = in(reg) cave.address(),
                in("rcx") 12_usize,
                in("rdx") 34_usize,
                in("r8") 56_usize,
                // the rule the game sorts by, which the mod knows by itself
                in("r9") 99_usize,
                in("r13") 78_usize,
                out("r12") _,
                lateout("rax") answered,
                clobber_abi("system"),
            );
        }
        assert_eq!(answered, 12_345_678);
    }
}
