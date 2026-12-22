//! The cave the ground's loads and the streamer's margin go through. Its
//! first part jumps on to the mod's load. Its second takes the place of the
//! instruction that loads the margin into `ecx`, asks the mod for it and
//! goes back.

use crate::patch::code;

/// Where the margin's part starts in the cave.
pub(super) const MARGIN_AT: usize = code::JUMP_LEN;

const MARGIN_LEN: usize = 28;

pub(super) const CAVE_LEN: usize = MARGIN_AT + MARGIN_LEN;

/// The code before the callback's address. The game's code calls it from a
/// 16 byte boundary, so the return address, one push and 0x20 of shadow
/// space call the callback on the boundary the ABI wants. Of the registers a
/// call may change the game still needs `rdx` alone, since it has just come
/// back from a call of its own.
const BEFORE_CALLBACK: [u8; 10] = [
    0x52, // push rdx, the tiles in use and waited for
    0x48, 0x83, 0xEC, 0x20, // sub rsp, 0x20
    0x48, 0x89, 0xD9, // mov rcx, rbx, the streaming object
    0x48, 0xB8, // mov rax, imm64
];

/// The code after it.
const AFTER_CALLBACK: [u8; 10] = [
    0xFF, 0xD0, // call rax
    0x48, 0x83, 0xC4, 0x20, // add rsp, 0x20
    0x89, 0xC1, // mov ecx, eax, the margin
    0x5A, // pop rdx
    0xC3, // ret
];

/// The cave's bytes for the mod's load and its margin at these addresses.
pub(super) fn cave(load: usize, margin: usize) -> [u8; CAVE_LEN] {
    let mut bytes = [0; CAVE_LEN];
    let code = code::jump(load)
        .into_iter()
        .chain(BEFORE_CALLBACK)
        .chain(margin.to_le_bytes())
        .chain(AFTER_CALLBACK);
    for (slot, byte) in bytes.iter_mut().zip(code) {
        *slot = byte;
    }
    bytes
}

#[cfg(test)]
mod tests {
    use std::arch::asm;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::patch::{Cave, Image};

    static ASKED_WITH: AtomicUsize = AtomicUsize::new(0);

    extern "system" fn margin(streaming: usize) -> u32 {
        ASKED_WITH.store(streaming, Ordering::SeqCst);
        2_180
    }

    extern "system" fn load(texture: usize, answer: usize, threads: usize, level: i32) -> usize {
        texture + answer + threads + usize::try_from(level).unwrap()
    }

    fn filled() -> Cave {
        let cave = Cave::reserve(Image::main().unwrap(), CAVE_LEN).unwrap();
        let load = load as extern "system" fn(usize, usize, usize, i32) -> usize;
        let margin = margin as extern "system" fn(usize) -> u32;
        cave.fill(&super::cave(load as usize, margin as usize))
            .unwrap();
        cave
    }

    #[test]
    fn the_margin_comes_back_in_ecx_and_the_tiles_in_edx_stay() {
        let cave = filled();
        let (streaming, tiles) = (0x7777_usize, 9_550_u64);
        let (answer, kept): (u64, u64);
        // SAFETY: the stub keeps rdx and every register the ABI says a call keeps, and the stack is on a 16 byte boundary before the call, as in the game's code.
        unsafe {
            asm!(
                "push rbx",
                "mov rbx, {streaming}",
                "mov r12, rsp",
                "and rsp, -16",
                "call {stub}",
                "mov rsp, r12",
                "pop rbx",
                stub = in(reg) cave.address() + MARGIN_AT,
                streaming = in(reg) streaming,
                inout("rdx") tiles => kept,
                out("rcx") answer,
                out("r12") _,
                out("rax") _,
                out("r8") _,
                out("r9") _,
                out("r10") _,
                out("r11") _,
            );
        }
        assert_eq!((answer, kept), (2_180, tiles));
        assert_eq!(ASKED_WITH.load(Ordering::SeqCst), streaming);
    }

    #[test]
    fn a_load_goes_on_to_the_mod_with_its_four_arguments() {
        let cave = filled();
        // SAFETY: the cave starts with a jump to a function of this type.
        let through = unsafe {
            std::mem::transmute::<usize, extern "system" fn(usize, usize, usize, i32) -> usize>(
                cave.address(),
            )
        };
        assert_eq!(through(0x1000, 0x200, 0x30, 4), 0x1234);
    }
}
