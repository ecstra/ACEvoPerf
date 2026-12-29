//! The stub the slot loop's yield call is pointed at. It hands the mod the
//! loop's cancel flag and the streaming object, then jumps on into the
//! game's own yield, with unwind data so a stack walk passes through it.

use engine::patch::code;

/// The stub's code.
pub(super) const STUB_LEN: usize = 40;

/// Where the stub's unwind data starts in the cave.
pub(super) const UNWIND_AT: usize = 40;

/// Where the stub's function table entry starts in the cave.
pub(super) const FUNCTION_ENTRY_AT: usize = 48;

/// The whole cave, the code, its unwind data and its function table entry.
pub(super) const CAVE_LEN: usize = 60;

const _: () = assert!(UNWIND_AT >= STUB_LEN && FUNCTION_ENTRY_AT >= UNWIND_AT + UNWIND.len());

/// Where the game's call enters, past the cave above. It adds the register
/// that names the waiting texture to what the stub hands the callback and
/// jumps on to the stub. It touches no stack, so it needs no unwind data.
pub(super) const ENTRY_AT: usize = 64;

const _: () = assert!(ENTRY_AT >= CAVE_LEN);

/// The entry's code, `mov r9, r12`, where the texture keeps its count of
/// tiles, and the jump.
pub(super) const ENTRY_LEN: usize = 19;

/// The entry's bytes for a stub at this address.
pub(super) fn entry(stub: usize) -> [u8; ENTRY_LEN] {
    let [
        j0,
        j1,
        j2,
        j3,
        j4,
        j5,
        j6,
        j7,
        j8,
        j9,
        j10,
        j11,
        j12,
        j13,
        j14,
        j15,
    ] = code::jump(stub);
    [
        0x4D, 0x89, 0xE1, j0, j1, j2, j3, j4, j5, j6, j7, j8, j9, j10, j11, j12, j13, j14, j15,
    ]
}

/// The code before the callback's address. The game's call leaves the stack
/// eight bytes off a 16 byte boundary, so one push and 0x20 of shadow space
/// call the callback on the boundary the ABI wants.
const BEFORE_CALLBACK: [u8; 13] = [
    0x51, // push rcx, the yield's argument
    0x48, 0x83, 0xEC, 0x20, // sub rsp, 0x20
    0x48, 0x89, 0xFA, // mov rdx, rdi, the cancel flag
    0x4D, 0x89, 0xF0, // mov r8, r14, the streaming object
    0x48, 0xB8, // mov rax, imm64
];

/// The code between the callback's address and the yield's.
const BEFORE_ORIGINAL: [u8; 9] = [
    0xFF, 0xD0, // call rax
    0x48, 0x83, 0xC4, 0x20, // add rsp, 0x20
    0x59, // pop rcx
    0x48, 0xB8, // mov rax, imm64
];

/// The jump into the game's own yield, which returns to the loop.
const JUMP: [u8; 2] = [0xFF, 0xE0]; // jmp rax

/// `UNWIND_INFO` version 1 with a five byte prologue: `sub rsp, 0x20`
/// ending at 5, as `UWOP_ALLOC_SMALL` of 0x20, and `push rcx` ending at 1,
/// as `UWOP_PUSH_NONVOL` of register 1.
const UNWIND: [u8; 8] = [0x01, 0x05, 0x02, 0x00, 0x05, 0x32, 0x01, 0x10];

/// The cave's bytes for a callback and the game's yield at these addresses.
pub(super) fn cave(callback: usize, original: usize) -> [u8; CAVE_LEN] {
    let mut bytes = [0; CAVE_LEN];
    let callback = callback.to_le_bytes();
    let original = original.to_le_bytes();
    let code = BEFORE_CALLBACK
        .iter()
        .chain(&callback)
        .chain(&BEFORE_ORIGINAL)
        .chain(&original)
        .chain(&JUMP);
    for (slot, byte) in bytes.iter_mut().zip(code) {
        *slot = *byte;
    }
    for (slot, byte) in bytes.iter_mut().skip(UNWIND_AT).zip(UNWIND) {
        *slot = byte;
    }
    let entry = [0, STUB_LEN, UNWIND_AT]
        .into_iter()
        .flat_map(|word| u32::try_from(word).unwrap_or(0).to_le_bytes());
    for (slot, byte) in bytes.iter_mut().skip(FUNCTION_ENTRY_AT).zip(entry) {
        *slot = byte;
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALLBACK: usize = 0x1122_3344_5566_7788;
    const ORIGINAL: usize = 0x7FF7_DE1F_0336;

    #[test]
    fn the_stub_passes_the_flag_and_the_streamer_then_jumps_on() {
        let cave = cave(CALLBACK, ORIGINAL);
        let expected: [u8; STUB_LEN] = [
            0x51, // push rcx
            0x48, 0x83, 0xEC, 0x20, // sub rsp, 0x20
            0x48, 0x89, 0xFA, // mov rdx, rdi
            0x4D, 0x89, 0xF0, // mov r8, r14
            0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // mov rax, callback
            0xFF, 0xD0, // call rax
            0x48, 0x83, 0xC4, 0x20, // add rsp, 0x20
            0x59, // pop rcx
            0x48, 0xB8, 0x36, 0x03, 0x1F, 0xDE, 0xF7, 0x7F, 0x00, 0x00, // mov rax, original
            0xFF, 0xE0, // jmp rax
        ];
        assert_eq!(cave[..STUB_LEN], expected);
    }

    #[test]
    fn the_unwind_data_undoes_the_push_and_the_shadow_space() {
        let cave = cave(CALLBACK, ORIGINAL);
        let unwind = [
            0x01, // version 1, no flags
            0x05, // the prologue is 5 bytes
            0x02, // two codes
            0x00, // no frame register
            0x05, 0x32, // at 5, allocate 0x20 on the stack
            0x01, 0x10, // at 1, push rcx
        ];
        assert_eq!(cave[UNWIND_AT..UNWIND_AT + unwind.len()], unwind);
    }

    #[test]
    fn the_function_entry_covers_the_stub_and_names_its_unwind_data() {
        let cave = cave(CALLBACK, ORIGINAL);
        let entry = &cave[FUNCTION_ENTRY_AT..FUNCTION_ENTRY_AT + 12];
        let word = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().unwrap());
        assert_eq!(word(0), 0);
        assert_eq!(word(4), u32::try_from(STUB_LEN).unwrap());
        assert_eq!(word(8), u32::try_from(UNWIND_AT).unwrap());
    }

    #[test]
    fn the_unwind_data_and_the_entry_sit_on_four_byte_boundaries() {
        assert_eq!(UNWIND_AT % 4, 0);
        assert_eq!(FUNCTION_ENTRY_AT % 4, 0);
        assert_eq!(CAVE_LEN, FUNCTION_ENTRY_AT + 12);
    }
}
