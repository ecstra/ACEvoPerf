//! The code the game goes through for each buffer. A piece that shares is
//! marked in its object by the top bit of the word where the game keeps the
//! address a program may write a buffer at, which is never set for one.
//! Below the mark lies the piece's address on the card, and its place in the
//! block in four bytes the game leaves alone.
//!
//! None of the stubs touches the stack, so they need no unwind data.

use engine::patch::code;

use super::Buffer;

/// The mark of a piece that shares.
pub(super) const SHARES: u64 = 1 << 63;

const _: () = assert!(std::mem::offset_of!(Buffer, address) == 0x18);
const _: () = assert!(std::mem::offset_of!(Buffer, at) == 0x34);

/// Hands what a piece is filled through on to the mod's making at `make`,
/// as its eighth argument, which the game passes as zero.
pub(super) fn make(make: usize) -> Vec<u8> {
    const FILLING: [u8; 5] = [0x4C, 0x89, 0x7C, 0x24, 0x40]; // mov [rsp+40h],r15
    FILLING.into_iter().chain(code::jump(make)).collect()
}

/// Answers a piece's own address, or goes on with the game's `own` code.
pub(super) fn address(own: &[u8]) -> Vec<u8> {
    const PIECE: [u8; 12] = [
        0x48, 0x8B, 0x41, 0x18, // mov rax,[rcx+18h]
        0x48, 0x0F, 0xBA, 0xF0, 0x3F, // btr rax,63
        0x73, 0x01, // jnc past the next
        0xC3, // ret
    ];
    PIECE.into_iter().chain(own.iter().copied()).collect()
}

/// Loads where a load's data goes with the game's own instruction `load`,
/// and adds the place of the piece it is for. `buffer` is the instruction
/// that takes the piece's object into `rax`, which is free here.
pub(super) fn fill(load: [u8; 7], buffer: [u8; 4]) -> Vec<u8> {
    const ADD: [u8; 14] = [
        0x48, 0x83, 0x78, 0x18, 0x00, // cmp qword ptr [rax+18h],0
        0x7D, 0x06, // jge past the next two
        0x8B, 0x40, 0x34, // mov eax,[rax+34h]
        0x48, 0x01, 0xC1, // add rcx,rax
        0xC3, // ret
    ];
    load.into_iter().chain(buffer).chain(ADD).collect()
}

/// Where the way into the game's own freeing starts in its stub.
pub(super) const OWN_FREE_AT: usize = 7;

/// Sends a piece's freeing on to the mod's at `free`. Any other buffer goes
/// on with the game's first instruction `first` and then its code at `rest`.
pub(super) fn free(free: usize, first: [u8; 5], rest: usize) -> Vec<u8> {
    const OTHERS: [u8; OWN_FREE_AT] = [
        0x48, 0x83, 0x79, 0x18, 0x00, // cmp qword ptr [rcx+18h],0
        0x7C, 0x15, // jl past the way into the game's own
    ];
    OTHERS
        .into_iter()
        .chain(first)
        .chain(code::jump(rest))
        .chain(code::jump(free))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::arch::asm;
    use std::ptr;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use engine::patch::{Cave, Image};

    use super::*;

    fn cave(code: &[u8]) -> usize {
        let cave = Cave::reserve(Image::main().unwrap(), code.len()).unwrap();
        cave.fill(code).unwrap();
        cave.address()
    }

    fn buffer(address: u64, at: u32) -> Buffer {
        Buffer {
            renderer: ptr::null(),
            memory: ptr::null_mut(),
            resource: ptr::null_mut(),
            address,
            kind: 0,
            heap: 2,
            counted: 0,
            named: 0,
            at,
        }
    }

    #[test]
    fn what_fills_a_piece_reaches_the_mod_with_the_other_arguments() {
        extern "system" fn made(
            first: usize,
            second: usize,
            third: u32,
            fourth: u32,
            fifth: usize,
            sixth: u32,
            seventh: u32,
            filling: usize,
        ) -> usize {
            let small = [third, fourth, sixth, seventh].map(|part| usize::try_from(part).unwrap());
            assert_eq!([first, second, fifth, filling], [11, 12, 15, 18]);
            assert_eq!(small, [13, 14, 16, 17]);
            99
        }
        let made =
            made as extern "system" fn(usize, usize, u32, u32, usize, u32, u32, usize) -> usize;
        let code = cave(&make(made as usize));
        let answered: usize;
        // SAFETY: the stub jumps to a function of the ABI's own, with the stack on a 16 byte boundary, the shadow space and all four stack arguments in their places.
        unsafe {
            asm!(
                "mov r12, rsp",
                "and rsp, -16",
                "sub rsp, 0x40",
                "mov qword ptr [rsp+0x20], 15",
                "mov qword ptr [rsp+0x28], 16",
                "mov qword ptr [rsp+0x30], 17",
                "mov qword ptr [rsp+0x38], 0",
                "call {code}",
                "mov rsp, r12",
                code = in(reg) code,
                in("rcx") 11_usize,
                in("rdx") 12_usize,
                in("r8") 13_usize,
                in("r9") 14_usize,
                in("r15") 18_usize,
                out("r12") _,
                lateout("rax") answered,
                clobber_abi("system"),
            );
        }
        assert_eq!(answered, 99);
    }

    #[test]
    fn a_piece_answers_its_own_address_and_any_other_buffer_the_game_s() {
        // the game's code, in place of which 7 comes back
        let own = [0xB8, 0x07, 0x00, 0x00, 0x00, 0xC3]; // mov eax,7, ret
        let code = cave(&address(&own));
        // SAFETY: the cave holds the stub, a function of one pointer that answers a number.
        let ask = unsafe {
            std::mem::transmute::<usize, unsafe extern "system" fn(*const Buffer) -> u64>(code)
        };
        for (word, answer) in [
            (SHARES | 0x12_3456_7800, 0x12_3456_7800),
            (0, 7),
            // an address a program writes at, as buffers in shared memory have
            (0x7FFF_1234_0000, 7),
        ] {
            let buffer = buffer(word, 0x300);
            // SAFETY: the stub only reads the object, which lives for the call.
            assert_eq!(unsafe { ask(&raw const buffer) }, answer, "{word:#X}");
        }
    }

    /// Runs a filling stub with the load in the register its code reads.
    fn filled(code: usize, load: &[usize; 17], in_rbx: bool) -> usize {
        let load = load.as_ptr();
        let (rbx, r14) = if in_rbx {
            (load, ptr::null())
        } else {
            (ptr::null(), load)
        };
        let place: usize;
        // SAFETY: the stub reads the load and its object, which live for the call, and changes rax, rcx and the flags alone.
        unsafe {
            asm!(
                "xchg rbx, rsi",
                "call rdx",
                "xchg rbx, rsi",
                inout("rsi") rbx => _,
                in("rdx") code,
                in("r14") r14,
                out("rax") _,
                lateout("rcx") place,
            );
        }
        place
    }

    #[test]
    fn a_load_goes_to_the_piece_s_place_in_its_block() {
        let from_rbx = cave(&fill(
            [0x48, 0x8B, 0x8B, 0x80, 0x00, 0x00, 0x00],
            [0x48, 0x8B, 0x43, 0x68],
        ));
        let from_r14 = cave(&fill(
            [0x49, 0x8B, 0x8E, 0x80, 0x00, 0x00, 0x00],
            [0x49, 0x8B, 0x46, 0x68],
        ));
        for (word, place) in [
            (SHARES | 0x1000, 0x3F_FF00 + 24),
            (0, 24),
            (0x7FFF_1234_0000, 24),
        ] {
            let buffer = buffer(word, 0x3F_FF00);
            let mut load = [0; 17];
            load[13] = (&raw const buffer).addr();
            load[16] = 24;
            assert_eq!(filled(from_rbx, &load, true), place, "{word:#X}");
            assert_eq!(filled(from_r14, &load, false), place, "{word:#X}");
        }
    }

    #[test]
    fn a_piece_s_freeing_reaches_the_mod_and_any_other_the_game() {
        static OURS: AtomicUsize = AtomicUsize::new(0);
        extern "system" fn ours(buffer: usize) {
            OURS.store(buffer, Ordering::SeqCst);
        }
        // the rest of the game's code writes 5 where the first instruction left rbx
        let rest = [0x48, 0xC7, 0x44, 0x24, 0x08, 0x05, 0x00, 0x00, 0x00, 0xC3];
        let first = [0x48, 0x89, 0x5C, 0x24, 0x08]; // mov [rsp+8],rbx
        let ours = ours as extern "system" fn(usize);
        let code = cave(&free(ours as usize, first, cave(&rest)));
        let run = |code: usize, buffer: &Buffer| -> usize {
            let left: usize;
            // SAFETY: the stub and what it goes to keep to the ABI, with the stack on a 16 byte boundary and shadow space, whose first word is read after.
            unsafe {
                asm!(
                    "mov r12, rsp",
                    "and rsp, -16",
                    "sub rsp, 0x20",
                    "mov qword ptr [rsp], 0",
                    "call {code}",
                    "mov rax, [rsp]",
                    "mov rsp, r12",
                    code = in(reg) code,
                    lateout("rax") left,
                    in("rcx") ptr::from_ref(buffer),
                    out("r12") _,
                    clobber_abi("system"),
                );
            }
            left
        };
        for word in [0, 0x7FFF_1234_0000] {
            assert_eq!(run(code, &buffer(word, 0)), 5, "{word:#X}");
            assert_eq!(OURS.load(Ordering::SeqCst), 0);
        }
        let piece = buffer(SHARES | 1, 0);
        assert_eq!(run(code, &piece), 0);
        assert_eq!(OURS.load(Ordering::SeqCst), (&raw const piece).addr());
        // the way into the game's own freeing takes a piece too
        assert_eq!(run(code + OWN_FREE_AT, &piece), 5);
    }
}
