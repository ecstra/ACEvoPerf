//! Where the game makes the pipelines of the three shaders that shade the
//! corners, each time it builds its renderer.

use super::{CallSpot, ShaderHandover};

/// One of the three.
pub struct CornerShader {
    pub handover: ShaderHandover,
    /// Behind it, the call that has the pipeline made, with its description in
    /// `r8`, the game's device in `rdx` and the room for it in `rcx`.
    pub make: CallSpot,
}

/// The description, the device and the room, and the call.
const fn make(run: usize, bytes: &'static [u8; 15]) -> CallSpot {
    CallSpot {
        run,
        bytes,
        call_at: 10,
        thunk: 0x1A_7C74,
    }
}

const fn take(run: usize, bytes: &'static [u8; 22]) -> CallSpot {
    CallSpot {
        run,
        bytes,
        call_at: 17,
        thunk: 0x17_C8A8,
    }
}

/// Of the 0.10.2 exe, in the order they run. The first works the shade out at
/// half size, the second smooths it over time, the third makes it as large as
/// the picture.
pub(super) const BUILD_0_10_2: [CornerShader; 3] = [
    CornerShader {
        handover: ShaderHandover {
            take: take(
                0x220_3017,
                &[
                    0x41, 0xB8, 0x38, 0x1D, 0x00, 0x00, // mov r8d,1D38h
                    0x48, 0x8D, 0x15, 0x2C, 0x07, 0xFB, 0x02, // lea rdx,[shader]
                    0x48, 0x8D, 0x4D, 0x20, // lea rcx,[rbp+20h]
                    0xE8, 0x7B, 0x98, 0xF7, 0xFD, // call
                ],
            ),
            shader: 0x51B_3750,
            shader_start: [
                0x44, 0x58, 0x42, 0x43, 0x8D, 0xE5, 0x31, 0x01, 0xEF, 0x67, 0x8B, 0xC9, 0xDC, 0x2A,
                0x6B, 0x98, 0xC6, 0x87, 0xD1, 0x8D, 0x01, 0x00, 0x00, 0x00, 0x38, 0x1D, 0x00, 0x00,
            ],
        },
        make: make(
            0x220_3056,
            &[
                0x4C, 0x8D, 0x45, 0x20, // lea r8,[rbp+20h]
                0x48, 0x8B, 0xD6, // mov rdx,rsi
                0x48, 0x8B, 0xC8, // mov rcx,rax
                0xE8, 0x0F, 0x4C, 0xFA, 0xFD, // call
            ],
        ),
    },
    CornerShader {
        handover: ShaderHandover {
            take: take(
                0x220_39F5,
                &[
                    0x41, 0xB8, 0xB0, 0x1A, 0x00, 0x00, // mov r8d,1AB0h
                    0x48, 0x8D, 0x15, 0x2E, 0x2C, 0xFB, 0x02, // lea rdx,[shader]
                    0x48, 0x8D, 0x4D, 0x20, // lea rcx,[rbp+20h]
                    0xE8, 0x9D, 0x8E, 0xF7, 0xFD, // call
                ],
            ),
            shader: 0x51B_6630,
            shader_start: [
                0x44, 0x58, 0x42, 0x43, 0xB6, 0xB5, 0xAD, 0x20, 0x72, 0xB4, 0xE2, 0x7C, 0x9A, 0xC7,
                0x7B, 0xDC, 0xEA, 0x8E, 0x76, 0x91, 0x01, 0x00, 0x00, 0x00, 0xB0, 0x1A, 0x00, 0x00,
            ],
        },
        make: make(
            0x220_3A34,
            &[
                0x4C, 0x8D, 0x45, 0x20, // lea r8,[rbp+20h]
                0x48, 0x8B, 0xD6, // mov rdx,rsi
                0x48, 0x8B, 0xC8, // mov rcx,rax
                0xE8, 0x31, 0x42, 0xFA, 0xFD, // call
            ],
        ),
    },
    CornerShader {
        handover: ShaderHandover {
            take: take(
                0x220_34AD,
                &[
                    0x41, 0xB8, 0xA0, 0x11, 0x00, 0x00, // mov r8d,11A0h
                    0x48, 0x8D, 0x15, 0xD6, 0x1F, 0xFB, 0x02, // lea rdx,[shader]
                    0x48, 0x8D, 0x4D, 0x20, // lea rcx,[rbp+20h]
                    0xE8, 0xE5, 0x93, 0xF7, 0xFD, // call
                ],
            ),
            shader: 0x51B_5490,
            shader_start: [
                0x44, 0x58, 0x42, 0x43, 0x66, 0x89, 0x37, 0x07, 0xC0, 0xD3, 0xF4, 0xF3, 0x79, 0xF9,
                0x01, 0xD0, 0x60, 0x75, 0xAE, 0x51, 0x01, 0x00, 0x00, 0x00, 0xA0, 0x11, 0x00, 0x00,
            ],
        },
        make: make(
            0x220_34EC,
            &[
                0x4C, 0x8D, 0x45, 0x20, // lea r8,[rbp+20h]
                0x48, 0x8B, 0xD6, // mov rdx,rsi
                0x48, 0x8B, 0xC8, // mov rcx,rax
                0xE8, 0x79, 0x47, 0xFA, 0xFD, // call
            ],
        ),
    },
];

#[cfg(test)]
mod tests {
    use super::super::BUILDS;
    use super::super::tests::call_goes_to;
    use super::*;

    fn shaders() -> Vec<&'static CornerShader> {
        let shaders: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.corner_shaders.as_ref())
            .flatten()
            .collect();
        assert_eq!(shaders.len(), 3);
        shaders
    }

    #[test]
    fn each_call_loads_the_place_and_the_length_of_its_own_shader() {
        for CornerShader { handover, .. } in shaders() {
            let take = &handover.take;
            assert_eq!(call_goes_to(take), take.thunk);
            assert_eq!(take.bytes[2..6], handover.shader_start[24..28]);
            let displacement = i32::from_le_bytes(take.bytes[9..13].try_into().unwrap());
            let loaded = (take.run + 13).checked_add_signed(isize::try_from(displacement).unwrap());
            assert_eq!(loaded, Some(handover.shader));
            assert_eq!(handover.shader_start[..4], *b"DXBC");
        }
    }

    #[test]
    fn each_pipeline_is_made_right_behind_the_handing_over_of_its_shader() {
        for CornerShader { handover, make } in shaders() {
            assert_eq!(call_goes_to(make), make.thunk);
            let between = make.run - (handover.take.run + handover.take.bytes.len());
            assert!(between < 0x40, "{between:#x} bytes");
        }
    }
}
