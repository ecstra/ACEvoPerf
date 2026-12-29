//! The two stubs in a pass of the texture streamer. Neither touches the
//! stack, so they need no unwind data.
//!
//! The sorting of the asks goes through the first. The game's call names the
//! list and the rule to sort by, and the streamer lies in a register the
//! game keeps over it. The stub hands the streamer on in place of the rule,
//! which the mod knows, and jumps into the mod.
//!
//! The second takes the place of the game's note of its room, right before
//! the game counts that room down ask by ask. The loads that follow are held
//! against the whole room with the idle textures in it, so only the count
//! goes without their tiles.

use engine::patch::code;

/// Hands the streamer on as the fourth argument.
const STREAMER: [u8; 3] = [0x4D, 0x89, 0xE9]; // mov r9, r13

/// The stub that goes on to the mod's sorting at `sort`.
pub(super) fn stub(sort: usize) -> Vec<u8> {
    STREAMER.into_iter().chain(code::jump(sort)).collect()
}

/// The stub that notes the room as the game does, with its own instruction
/// `note`, and then takes the tiles at `held` off the count in `edi`, down
/// to none. Of the other registers it changes `rax` alone, which the game
/// sets anew right after.
pub(super) fn room(note: [u8; 7], held: usize) -> Vec<u8> {
    const MOV_RAX: [u8; 2] = [0x48, 0xB8]; // mov rax, imm64
    const TAKE_OFF: [u8; 7] = [
        0x2B, 0x38, // sub edi, [rax]
        0x73, 0x02, // jae past the next
        0x31, 0xFF, // xor edi, edi
        0xC3, // ret
    ];
    note.into_iter()
        .chain(MOV_RAX)
        .chain(held.to_le_bytes())
        .chain(TAKE_OFF)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::arch::asm;
    use std::sync::atomic::AtomicU32;

    use engine::patch::{Cave, Image};

    use super::*;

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

    #[test]
    fn the_count_goes_without_the_held_tiles_and_the_note_does_not() {
        /// mov [r13+15Ch],edi
        const NOTE: [u8; 7] = [0x41, 0x89, 0xBD, 0x5C, 0x01, 0x00, 0x00];
        for (room, held, counted) in [
            (15_000_u32, 768_u32, 14_232_u32),
            (15_000, 0, 15_000),
            (768, 768, 0),
            (500, 768, 0),
            (0, 768, 0),
        ] {
            let held = AtomicU32::new(held);
            let code = super::room(NOTE, held.as_ptr().addr());
            let cave = Cave::reserve(Image::main().unwrap(), code.len()).unwrap();
            cave.fill(&code).unwrap();
            let mut streamer = [0_u32; 0x15C / 4 + 1];
            let left: u32;
            let kept: [u64; 3];
            // SAFETY: the stub writes into the array above, reads the count beside it and changes no register but rax and rdi.
            unsafe {
                let [mut rcx, mut rdx, mut rsi] = [1_u64, 2, 3];
                asm!(
                    "call {cave}",
                    cave = in(reg) cave.address(),
                    inout("edi") room => left,
                    in("r13") streamer.as_mut_ptr(),
                    inout("rcx") rcx,
                    inout("rdx") rdx,
                    inout("rsi") rsi,
                    out("rax") _,
                );
                kept = [rcx, rdx, rsi];
            }
            assert_eq!((left, streamer[0x15C / 4]), (counted, room));
            assert_eq!(kept, [1, 2, 3]);
        }
    }
}
