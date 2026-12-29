//! The stub the asking for a tile's detail goes through. The game's call
//! names only the texture, and the tile lies in registers the game keeps
//! over it. The stub hands them on as three more arguments and jumps into
//! the mod. It touches no stack, so it needs no unwind data.

use engine::patch::code;

/// Hands the tile's level, x and z on, from where the game has them at that
/// call. Of the registers a call may change it needs none there but `rcx`.
const TILE: [u8; 10] = [
    0x44, 0x89, 0xF2, // mov edx, r14d
    0x45, 0x89, 0xF8, // mov r8d, r15d
    0x44, 0x8B, 0x4D, 0x90, // mov r9d, [rbp-70h]
];

/// The stub that goes on to the mod's answer at `answer`.
pub(super) fn stub(answer: usize) -> Vec<u8> {
    TILE.into_iter().chain(code::jump(answer)).collect()
}

#[cfg(test)]
mod tests {
    use std::arch::asm;

    use engine::patch::{Cave, Image};

    use super::*;

    /// Tells every argument apart in one number.
    extern "system" fn answer(texture: usize, level: u32, x: i32, z: i32) -> i32 {
        assert_eq!(texture, 0x7777_0000_1111);
        i32::try_from(level).unwrap() * 1_000_000 + x * 1000 + z
    }

    #[test]
    fn the_tile_the_game_asks_about_reaches_the_mod() {
        let ours = answer as extern "system" fn(usize, u32, i32, i32) -> i32;
        let code = stub(ours as usize);
        let cave = Cave::reserve(Image::main().unwrap(), code.len()).unwrap();
        cave.fill(&code).unwrap();
        for (level, x, z) in [(0_u32, 63_i32, 5_i32), (1, -17, -300), (6, 0, 2)] {
            // the game's frame, with the tile's z 70h bytes before where rbp points
            let mut frame = [0_i32; 40];
            frame[4] = z;
            let base = frame.as_ptr().addr() + 4 * 4 + 0x70;
            let answered: i32;
            // SAFETY: the stub reads the frame above and jumps to a function of the ABI's own, the stack is on a 16 byte boundary with shadow space before the call, and rbp is put back.
            unsafe {
                asm!(
                    "push rbp",
                    "sub rsp, 0x28",
                    "mov rbp, {base}",
                    "call {cave}",
                    "add rsp, 0x28",
                    "pop rbp",
                    base = in(reg) base,
                    cave = in(reg) cave.address(),
                    in("rcx") 0x7777_0000_1111_usize,
                    in("r14") u64::from(level),
                    in("r15") u64::from(x.cast_unsigned()),
                    lateout("eax") answered,
                    clobber_abi("system"),
                );
            }
            assert_eq!(answered, answer(0x7777_0000_1111, level, x, z));
        }
    }
}
