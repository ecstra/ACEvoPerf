//! The stub the shader's handing over is pointed at. It names another shader
//! where the game named its own, then jumps on into the game's call. It
//! touches no stack, so it needs no unwind data.

/// The stub's length.
pub(super) const STUB_LEN: usize = 28;

/// The stub that hands the shader at `place`, `length` bytes long, to the
/// game's call at `original`.
pub(super) fn stub(place: usize, length: u32, original: usize) -> [u8; STUB_LEN] {
    let [p0, p1, p2, p3, p4, p5, p6, p7] = place.to_le_bytes();
    let [l0, l1, l2, l3] = length.to_le_bytes();
    let [o0, o1, o2, o3, o4, o5, o6, o7] = original.to_le_bytes();
    [
        0x48, 0xBA, p0, p1, p2, p3, p4, p5, p6, p7, // mov rdx, place
        0x41, 0xB8, l0, l1, l2, l3, // mov r8d, length
        0x48, 0xB8, o0, o1, o2, o3, o4, o5, o6, o7, // mov rax, original
        0xFF, 0xE0, // jmp rax
    ]
}

#[cfg(test)]
#[expect(unsafe_code, reason = "a test calls through the stub as the game does")]
mod tests {
    use engine::patch::{Cave, Image};

    use super::*;

    #[test]
    fn the_stub_names_the_shader_and_jumps_on() {
        assert_eq!(
            stub(0x1122_3344_5566_7788, 0x5318, 0x7FF7_4017_C8A8),
            [
                0x48, 0xBA, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // mov rdx, place
                0x41, 0xB8, 0x18, 0x53, 0x00, 0x00, // mov r8d, length
                0x48, 0xB8, 0xA8, 0xC8, 0x17, 0x40, 0xF7, 0x7F, 0x00,
                0x00, // mov rax, original
                0xFF, 0xE0, // jmp rax
            ]
        );
    }

    /// Stands in for the game's call, which takes the pipeline's description,
    /// the shader and its length.
    extern "system" fn take(into: usize, shader: usize, length: usize) -> usize {
        assert_eq!(into, 0x1111);
        shader + length
    }

    #[test]
    fn the_call_gets_the_new_shader_and_keeps_the_description() {
        type Take = extern "system" fn(usize, usize, usize) -> usize;
        let cave = Cave::reserve(Image::main().unwrap(), STUB_LEN).unwrap();
        let original: Take = take;
        cave.fill(&stub(0x5000, 0x300, original as usize)).unwrap();
        // SAFETY: the stub jumps to a function of this type and changes only two of its arguments, and the cave lives as long as the process.
        let through = unsafe { std::mem::transmute::<usize, Take>(cave.address()) };
        assert_eq!(through(0x1111, 0x2222, 0x3333), 0x5300);
    }
}
