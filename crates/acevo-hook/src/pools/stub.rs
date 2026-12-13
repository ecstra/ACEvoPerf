//! The stub the pool sizing handoff's call is pointed at. It stores the
//! renderer and the mesh budget block the game hands over, then jumps on
//! into the game's call. It touches no stack, so it needs no unwind data.

/// The stub's length.
pub(crate) const STUB_LEN: usize = 29;

/// The stub for two slots at `slots` and the game's call at `original`.
pub(crate) fn stub(slots: usize, original: usize) -> [u8; STUB_LEN] {
    const MOV_RAX: [u8; 2] = [0x48, 0xB8]; // mov rax, imm64
    const STORE: [u8; 7] = [
        0x48, 0x89, 0x08, // mov [rax], rcx, the renderer
        0x4C, 0x89, 0x40, 0x08, // mov [rax+8], r8, the mesh budget block
    ];
    const JUMP: [u8; 2] = [0xFF, 0xE0]; // jmp rax
    let slots = slots.to_le_bytes();
    let original = original.to_le_bytes();
    let mut bytes = [0; STUB_LEN];
    let code = MOV_RAX
        .iter()
        .chain(&slots)
        .chain(&STORE)
        .chain(&MOV_RAX)
        .chain(&original)
        .chain(&JUMP);
    for (slot, byte) in bytes.iter_mut().zip(code) {
        *slot = *byte;
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stub_stores_the_renderer_and_the_block_then_jumps_on() {
        let expected: [u8; STUB_LEN] = [
            0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // mov rax, slots
            0x48, 0x89, 0x08, // mov [rax], rcx
            0x4C, 0x89, 0x40, 0x08, // mov [rax+8], r8
            0x48, 0xB8, 0xF6, 0x14, 0x0A, 0x40, 0xF7, 0x7F, 0x00, 0x00, // mov rax, original
            0xFF, 0xE0, // jmp rax
        ];
        assert_eq!(stub(0x1122_3344_5566_7788, 0x7FF7_400A_14F6), expected);
    }
}
