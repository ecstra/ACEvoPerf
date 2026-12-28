//! Where the game has Direct3D make a pipeline, a finished set of shaders
//! with all that says how it draws.

use super::Thunk;

/// Every pipeline of the game's own comes from one function. It is handed
/// the room for the answer, the game's own device and the description, has
/// Direct3D make the pipeline and throws where that fails.
pub struct Pipelines {
    /// The making, with the room into `rcx`, which it answers, the device
    /// into `rdx` and the description into `r8`.
    pub make: Thunk,
    /// In there, the taking of Direct3D's device, `mov rbx,[rdx+..]`, and its
    /// own making of a pipeline from a row of parts, `call [rax+178h]`.
    pub create: (usize, &'static [u8]),
}

/// Where these structures keep what the mod reads.
pub mod layout {
    /// In the game's device the pointer to Direct3D's.
    pub const DEVICE_DIRECT: usize = 0x18;

    /// In a description the start and the end of its parts.
    pub const PARTS: [usize; 2] = [0x08, 0x10];
}

/// Of the 0.10.2 exe.
pub(super) const BUILD_0_10_2: Pipelines = Pipelines {
    make: Thunk {
        at: 0x1A_7C74,
        jump: [0xE9, 0x57, 0x2B, 0xEC, 0x01],
        function: 0x206_A7D0,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x20, // mov [rsp+20h],rbx
            0x57, // push rdi
            0x48, 0x81, 0xEC, 0x90, 0x00, 0x00, 0x00, // sub rsp,90h
            0x48, 0x8B, 0x05, 0xDC, 0x7A, 0x71, 0x04, // mov rax,[..]
            0x48, 0x33, 0xC4, // xor rax,rsp
            0x48, 0x89, 0x84, 0x24, 0x88, 0x00, 0x00, 0x00, // mov [rsp+88h],rax
            0x48, 0x8B, 0xF9, // mov rdi,rcx
            0x48, 0xC7, 0x01, 0x00, 0x00, 0x00, 0x00, // mov qword ptr [rcx],0
            0x49, 0x8B, 0x48, 0x08, // mov rcx,[r8+8]
            0x48, 0x89, 0x4C, 0x24, 0x28, // mov [rsp+28h],rcx
            0x49, 0x8B, 0x40, 0x10, // mov rax,[r8+10h]
            0x48, 0x2B, 0xC1, // sub rax,rcx
            0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
        ],
    },
    create: (
        0x206_A80E,
        &[
            0x48, 0x8B, 0x5A, 0x18, // mov rbx,[rdx+18h]
            0x48, 0x8B, 0xCF, // mov rcx,rdi
            0xE8, 0x95, 0xF8, 0xFA, 0xFD, // call, which answers the room
            0x4C, 0x8B, 0xC8, // mov r9,rax
            0x48, 0x8B, 0x03, // mov rax,[rbx]
            0x4C, 0x8D, 0x05, 0xD1, 0x08, 0x4A, 0x01, // lea r8,[..]
            0x48, 0x8D, 0x54, 0x24, 0x20, // lea rdx,[rsp+20h]
            0x48, 0x8B, 0xCB, // mov rcx,rbx
            0xFF, 0x90, 0x78, 0x01, 0x00, 0x00, // call [rax+178h]
            0x85, 0xC0, // test eax,eax
            0x78, 0x24, // js
            0x48, 0x8B, 0xC7, // mov rax,rdi
        ],
    ),
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::BUILDS;

    fn places() -> Vec<&'static Pipelines> {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.pipelines.as_ref())
            .collect();
        assert!(!places.is_empty());
        places
    }

    #[test]
    fn the_thunk_goes_to_the_function() {
        for place in places() {
            let [jump, way @ ..] = place.make.jump;
            assert_eq!(jump, 0xE9);
            let way = usize::try_from(u32::from_le_bytes(way)).unwrap();
            assert_eq!(place.make.at + 5 + way, place.make.function);
        }
    }

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for place in places() {
            // `mov rcx,[r8+..]` and `mov rax,[r8+..]`
            let parts = [44, 53].map(|at| usize::from(place.make.bytes[at]));
            assert_eq!(parts, layout::PARTS);
            assert_eq!(usize::from(place.create.1[3]), layout::DEVICE_DIRECT);
        }
    }
}
