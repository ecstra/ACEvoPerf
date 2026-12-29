//! The code a skeleton's views and copies go through. The game has both
//! start at the buffer's first byte. For one that shares, as `stub` marks
//! it, they have to start at its place in the block. Each piece of code here
//! stands in for a few of the game's own instructions, which it runs first.
//!
//! None of it touches the stack, so it needs no unwind data.

use super::Buffer;

const _: () = assert!(std::mem::offset_of!(Buffer, address) == 0x18);
const _: () = assert!(std::mem::offset_of!(Buffer, at) == 0x34);

/// Fills a view for reading with the size of an element, and with the first
/// element where the buffer in `rdi` shares.
pub(super) fn read_view() -> Vec<u8> {
    const SIZE: [u8; 4] = [0x89, 0x44, 0x24, 0x44]; // mov [rsp+44h],eax, the game's at 3Ch
    const CARD: [u8; 5] = [
        0x48, 0x8B, 0x4B, 0x18, // mov rcx,[rbx+18h], the game's
        0xC3, // ret
    ];
    SIZE.into_iter()
        .chain(first_element(0x38))
        .chain(CARD)
        .collect()
}

/// The same for a view for writing.
pub(super) fn write_view() -> Vec<u8> {
    const SIZE: [u8; 11] = [
        0x8B, 0x84, 0x24, 0xA8, 0x00, 0x00, 0x00, // mov eax,[rsp+0A8h], the game's at 0A0h
        0x89, 0x44, 0x24, 0x4C, // mov [rsp+4Ch],eax, the game's at 44h
    ];
    const RET: u8 = 0xC3;
    SIZE.into_iter()
        .chain(first_element(0x40))
        .chain([RET])
        .collect()
}

/// Writes the number of the first element to `rsp` plus `at`, the place of
/// the buffer in `rdi` divided by the size of an element in `eax`. It leaves
/// the word alone where the buffer does not share or an element has no size.
/// `r10` and `r11` are free in both of the game's functions.
fn first_element(at: u8) -> [u8; 32] {
    [
        0x48, 0x83, 0x7F, 0x18, 0x00, // cmp qword ptr [rdi+18h],0
        0x7D, 0x19, // jge past the rest
        0x85, 0xC0, // test eax,eax
        0x74, 0x15, // je past the rest
        0x41, 0x89, 0xC3, // mov r11d,eax
        0x49, 0x89, 0xD2, // mov r10,rdx
        0x8B, 0x47, 0x34, // mov eax,[rdi+34h]
        0x31, 0xD2, // xor edx,edx
        0x41, 0xF7, 0xF3, // div r11d
        0x4C, 0x89, 0xD2, // mov rdx,r10
        0x89, 0x44, 0x24, at, // mov [rsp+at],eax, whose upper half the game cleared
    ]
}

/// Loads where a copy goes to in the buffer in `r11`, and adds its place
/// where it shares.
pub(super) fn copy() -> Vec<u8> {
    vec![
        0x4C, 0x8B, 0x44, 0x24, 0x68, // mov r8,[rsp+68h], the game's at 60h
        0x49, 0x83, 0x7B, 0x18, 0x00, // cmp qword ptr [r11+18h],0
        0x7D, 0x07, // jge past the next two
        0x41, 0x8B, 0x43, 0x34, // mov eax,[r11+34h]
        0x49, 0x01, 0xC0, // add r8,rax
        0xC3, // ret
    ]
}

#[cfg(test)]
mod tests {
    use std::arch::asm;
    use std::ptr;

    use engine::patch::{Cave, Image};

    use super::super::stub::SHARES;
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

    /// The words of the game's stack a stub may see, and behind them its code.
    const FRAME: usize = 24;

    /// What the registers hold, going in and coming out.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Registers {
        rax: usize,
        rbx: usize,
        rcx: usize,
        rdx: usize,
        rdi: usize,
        r8: usize,
        r9: usize,
        r10: usize,
        r11: usize,
    }

    const REGISTERS: Registers = Registers {
        rax: 0x10,
        rbx: 0,
        rcx: 0x12,
        rdx: 0x13,
        rdi: 0,
        r8: 0x14,
        r9: 0x15,
        r10: 0x16,
        r11: 0x17,
    };

    /// Runs a stub with the game's stack laid out as `frame`.
    fn run(code: usize, frame: &mut [usize; FRAME], registers: Registers) -> Registers {
        let mut stack = [0; FRAME + 1];
        stack[..FRAME].copy_from_slice(frame);
        stack[FRAME] = code;
        let mut out = registers;
        // SAFETY: the frame is copied onto the real stack below everything in use and back after the call. The stub reads and writes that copy and the buffer in its register, which live for the call, and changes no register that is not named here.
        unsafe {
            asm!(
                "mov r12, rsp",
                "and rsp, -16",
                "sub rsp, 0xC0",
                "mov r14d, 24",
                "2:",
                "mov r15, [r13 + r14*8 - 8]",
                "mov [rsp + r14*8 - 8], r15",
                "dec r14",
                "jnz 2b",
                "mov r14, [r13 + 0xC0]",
                "xchg rbx, rsi",
                "call r14",
                "xchg rbx, rsi",
                "mov r14d, 24",
                "3:",
                "mov r15, [rsp + r14*8 - 8]",
                "mov [r13 + r14*8 - 8], r15",
                "dec r14",
                "jnz 3b",
                "mov rsp, r12",
                in("r13") stack.as_mut_ptr(),
                out("r12") _,
                out("r14") _,
                out("r15") _,
                inout("rax") out.rax,
                inout("rsi") out.rbx,
                inout("rcx") out.rcx,
                inout("rdx") out.rdx,
                inout("rdi") out.rdi,
                inout("r8") out.r8,
                inout("r9") out.r9,
                inout("r10") out.r10,
                inout("r11") out.r11,
            );
        }
        frame.copy_from_slice(&stack[..FRAME]);
        out
    }

    /// The buffers a stub meets, one that shares, one of the card's own and
    /// one a program writes, with the place each stands at.
    fn buffers() -> [(Buffer, usize); 3] {
        const AT: u32 = 3 * 16_384;
        [
            (buffer(SHARES | 0x1000, AT), 3 * 16_384),
            (buffer(0, AT), 0),
            (buffer(0x7FFF_1234_0000, AT), 0),
        ]
    }

    #[test]
    fn a_view_for_reading_starts_at_the_skeleton_s_first_bone() {
        let code = cave(&read_view());
        // what holds the card, with the card in its fourth word
        let holder = [0_usize, 0, 0, 0xCA4D];
        for (buffer, at) in buffers() {
            let mut frame = [0_usize; FRAME];
            frame[0x38 / 8] = 0xFFFF_FFFF_0000_0005;
            let given = Registers {
                rax: 64,
                rbx: holder.as_ptr().addr(),
                rdi: (&raw const buffer).addr(),
                ..REGISTERS
            };
            let left = run(code, &mut frame, given);
            assert_eq!(frame[0x30 / 8], at / 64);
            // five bones stay, with 64 bytes for each behind them
            assert_eq!(frame[0x38 / 8], (64 << 32) | 5);
            assert_eq!(left.rcx, 0xCA4D);
            assert_eq!(
                (left.rbx, left.rdx, left.rdi, left.r8, left.r9),
                (given.rbx, given.rdx, given.rdi, given.r8, given.r9)
            );
        }
    }

    #[test]
    fn a_view_for_writing_starts_there_too() {
        let code = cave(&write_view());
        for (buffer, at) in buffers() {
            let mut frame = [0_usize; FRAME];
            frame[0x40 / 8] = 0xFFFF_FFFF_0000_0005;
            frame[0xA0 / 8] = 64;
            let given = Registers {
                rdi: (&raw const buffer).addr(),
                ..REGISTERS
            };
            let left = run(code, &mut frame, given);
            assert_eq!(frame[0x38 / 8], at / 64);
            assert_eq!(frame[0x40 / 8], (64 << 32) | 5);
            assert_eq!(
                (left.rbx, left.rcx, left.rdx, left.rdi, left.r9),
                (given.rbx, given.rcx, given.rdx, given.rdi, given.r9)
            );
        }
    }

    #[test]
    fn a_view_of_plain_bytes_starts_where_the_game_has_it() {
        let holder = [0_usize; 4];
        let (sharing, _) = &buffers()[0];
        for (code, stride_at) in [(read_view(), None), (write_view(), Some(0xA0 / 8))] {
            let mut frame = [0_usize; FRAME];
            if let Some(stride_at) = stride_at {
                frame[stride_at] = 0;
            }
            let given = Registers {
                rax: 0,
                rbx: holder.as_ptr().addr(),
                rdi: ptr::from_ref(sharing).addr(),
                ..REGISTERS
            };
            run(cave(&code), &mut frame, given);
            assert_eq!((frame[0x30 / 8], frame[0x38 / 8]), (0, 0));
        }
    }

    #[test]
    fn a_copy_goes_to_the_skeleton_s_place_in_its_block() {
        let code = cave(&copy());
        for (buffer, at) in buffers() {
            let mut frame = [0_usize; FRAME];
            frame[0x60 / 8] = 320;
            let before = frame;
            let given = Registers {
                r11: (&raw const buffer).addr(),
                ..REGISTERS
            };
            let left = run(code, &mut frame, given);
            assert_eq!(left.r8, at + 320);
            assert_eq!(frame, before);
            // the method it calls next and its other arguments
            assert_eq!(
                (left.rcx, left.rdx, left.r9, left.r10),
                (given.rcx, given.rdx, given.r9, given.r10)
            );
        }
    }
}
