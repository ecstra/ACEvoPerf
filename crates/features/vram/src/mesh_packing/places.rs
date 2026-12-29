//! How the game handles the vertex and index buffers of its models, and the
//! two with the bones of a model that bends. Each is a buffer of the card's
//! own behind an object of `BUFFER_BYTES`.

use base::game_build::Version;
use engine::patch::{CallSpot, CodeSpot};

/// The vertex and index buffers.
pub struct Places {
    /// The calls that make a vertex and an index buffer whose data is at
    /// hand. `rcx` has the renderer's memory, `rdx` the bytes, `r8d` the
    /// state and `r9d` the kind. The stack has the pointer to the heap's
    /// type, then the flags and two numbers that are zero.
    pub make: [CallSpot; 2],
    /// Right after each, whether what is in `r15` has a list of commands to
    /// fill the buffer through. Without one a load of its own fills it.
    pub filling: [usize; 2],
    pub filling_bytes: [u8; 4],

    /// The function that answers a buffer's address on the card, whole.
    pub address: usize,
    pub address_bytes: [u8; 11],

    /// The two places where a load is told where in the buffer it goes, with
    /// the object in `rax`'s place in the load, which `rbx` and `r14` hold.
    pub fill: [usize; 2],
    pub fill_bytes: [[u8; 10]; 2],
    /// Where each of them took the card's buffer out of the object before.
    pub filled: [usize; 2],
    pub filled_bytes: [[u8; 8]; 2],

    /// The making of an object's memory, and how it is given back.
    pub new: CallSpot,
    pub delete: usize,
    pub delete_bytes: [u8; 18],
    /// The thunk that jump goes to.
    pub delete_thunk: usize,
}

/// The two buffers with the bones of a model that bends, one for each of
/// two frames, and the three functions they go through.
pub struct Skeletons {
    /// Asking for one, with the bytes of a bone into `r9` and how many bones
    /// there is room for into `r8`.
    pub ask: CallSpot,
    /// Before that, its kind, `mov dword ptr [rbp-..],kind`.
    pub kind: usize,
    pub kind_bytes: [u8; 7],
    /// The making of a buffer the card may write to, for this and others of
    /// its sort, with the flags and the heap's type onto the stack.
    pub make: CallSpot,
    /// Filling a view for reading, with the card's holder in `rbx`, the
    /// buffer's object in `rdi` and the bytes of an element in `eax`, up to
    /// `mov rcx,[rbx+18h]`, `mov [rsp+3Ch],eax`.
    pub read_view: CodeSpot,
    /// Filling a view for writing, with the buffer's object in `rdi`, up to
    /// `mov eax,[rsp+0A0h]`, `mov [rsp+44h],eax`.
    pub write_view: CodeSpot,
    /// Copying into a buffer, with its object in `r11`, up to
    /// `mov r8,[rsp+60h]`, where in it the copy goes.
    pub copy: CodeSpot,
}

/// The object behind each of the renderer's buffers, how long it is and where
/// it has the card's own buffer, an `ID3D12Resource`. Read on 0.10.2.
pub const BUFFER_BYTES: usize = 0x38;
pub const BUFFER_RESOURCE: usize = 0x10;

/// In a load that fills a buffer, the pointer to that object and where in the
/// buffer the data goes.
pub const LOAD_BUFFER: usize = 0x68;
pub const LOAD_PLACE: usize = 0x80;

/// What a skeleton is made as, room for 256 bones of 64 bytes, and the kind
/// the game counts it as. Its state as it is made is 0.
pub const SKELETON_BYTES: u64 = 0x4000;
pub const SKELETON_KIND: u32 = 0x2F;

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }
}

impl Skeletons {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Skeletons> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&SKELETONS_V0_10_2),
        }
    }
}

static V0_10_2: Places = Places {
    make: [
        CallSpot {
            run: 0x1E9_46B3,
            bytes: &[
                0x44, 0x8B, 0x4E, 0x20, // mov r9d,[rsi+20h], the kind
                0x41, 0xB8, 0x01, 0x00, 0x00, 0x00, // mov r8d,1, for vertices
                0x49, 0x8B, 0x0A, // mov rcx,[r10]
                0xE8, 0x9A, 0xCC, 0x27, 0xFE, // call
            ],
            call_at: 13,
            thunk: 0x11_135F,
        },
        CallSpot {
            run: 0x1E9_2348,
            bytes: &[
                0x44, 0x8B, 0x4E, 0x20, // mov r9d,[rsi+20h], the kind
                0x41, 0xB8, 0x02, 0x00, 0x00, 0x00, // mov r8d,2, for indices
                0x49, 0x8B, 0x0A, // mov rcx,[r10]
                0xE8, 0x05, 0xF0, 0x27, 0xFE, // call
            ],
            call_at: 13,
            thunk: 0x11_135F,
        },
    ],
    filling: [0x1E9_46FA, 0x1E9_238B],
    filling_bytes: [0x4D, 0x39, 0x6F, 0x08], // cmp [r15+8],r13, none
    address: 0x207_FA20,
    address_bytes: [
        0x48, 0x8B, 0x49, 0x10, // mov rcx,[rcx+10h]
        0x48, 0x8B, 0x01, // mov rax,[rcx]
        0x48, 0xFF, 0x60, 0x58, // jmp [rax+58h]
    ],
    fill: [0x21A_F3AC, 0x21A_F8FB],
    fill_bytes: [
        [0x48, 0x8B, 0x8B, 0x80, 0x00, 0x00, 0x00, 0x48, 0x03, 0xCF], // mov rcx,[rbx+80h], add rcx,rdi
        [0x49, 0x8B, 0x8E, 0x80, 0x00, 0x00, 0x00, 0x48, 0x03, 0xCB], // mov rcx,[r14+80h], add rcx,rbx
    ],
    filled: [0x21A_F34E, 0x21A_F8A5],
    filled_bytes: [
        [0x48, 0x8B, 0x43, 0x68, 0x48, 0x8B, 0x48, 0x10], // mov rax,[rbx+68h], mov rcx,[rax+10h]
        [0x49, 0x8B, 0x46, 0x68, 0x48, 0x8B, 0x48, 0x10], // mov rax,[r14+68h], mov rcx,[rax+10h]
    ],
    new: CallSpot {
        run: 0x207_8C21,
        bytes: &[
            0xB9, 0x38, 0x00, 0x00, 0x00, // mov ecx,38h
            0xE8, 0x61, 0x8D, 0xF9, 0xFD, // call
        ],
        call_at: 5,
        thunk: 0x1_198C,
    },
    delete: 0x1E9_7546,
    delete_bytes: [
        0xBA, 0x38, 0x00, 0x00, 0x00, // mov edx,38h
        0x48, 0x8B, 0xCB, // mov rcx,rbx
        0x48, 0x83, 0xC4, 0x20, // add rsp,20h
        0x5B, // pop rbx
        0xE9, 0x09, 0xD4, 0x2B, 0xFE, // jmp
    ],
    delete_thunk: 0x15_4961,
};

static SKELETONS_V0_10_2: Skeletons = Skeletons {
    ask: CallSpot {
        run: 0x20E_CC04,
        bytes: &[
            0x41, 0xB9, 0x40, 0x00, 0x00, 0x00, // mov r9d,40h
            0x41, 0xB8, 0x00, 0x01, 0x00, 0x00, // mov r8d,100h
            0x48, 0x8B, 0x17, // mov rdx,[rdi]
            0x49, 0x8B, 0xCC, // mov rcx,r12
            0xC5, 0xF8, 0x77, // vzeroupper
            0xE8, 0x7C, 0x7F, 0xFD, 0xFD, // call
        ],
        call_at: 21,
        thunk: 0xC_4B9A,
    },
    kind: 0x20E_CBE0,
    kind_bytes: [0xC7, 0x45, 0xEF, 0x2F, 0x00, 0x00, 0x00],
    make: CallSpot {
        run: 0x1E9_42B8,
        bytes: &[
            0x89, 0x44, 0x24, 0x30, // mov [rsp+30h],eax
            0xC7, 0x44, 0x24, 0x28, 0x04, 0x00, 0x00, 0x00, // mov dword ptr [rsp+28h],4
            0x48, 0x8D, 0x44, 0x24, 0x68, // lea rax,[rsp+68h]
            0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
            0xE8, 0x8C, 0xD0, 0x27, 0xFE, // call
        ],
        call_at: 22,
        thunk: 0x11_135F,
    },
    read_view: CodeSpot {
        run: 0x207_A360,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
            0x57, // push rdi
            0x48, 0x83, 0xEC, 0x50, // sub rsp,50h
            0x48, 0x8B, 0xDA, // mov rbx,rdx
            0x49, 0x8B, 0xF9, // mov rdi,r9
            0x48, 0x8D, 0x54, 0x24, 0x68, // lea rdx,[rsp+68h]
            0xE8, 0xF7, 0xAD, 0x0E, 0xFE, // call
            0x8B, 0x8C, 0x24, 0x80, 0x00, 0x00, 0x00, // mov ecx,[rsp+80h]
            0x33, 0xC0, // xor eax,eax
            0xC5, 0xF9, 0xEF, 0xC0, // vpxor xmm0,xmm0,xmm0
            0xC5, 0xFC, 0x11, 0x44, 0x24, 0x20, // vmovups [rsp+20h],ymm0
            0xC7, 0x44, 0x24, 0x24, 0x01, 0x00, 0x00, 0x00, // mov dword ptr [rsp+24h],1
            0x48, 0x89, 0x44, 0x24, 0x40, // mov [rsp+40h],rax
            0xC5, 0xF8, 0x77, // vzeroupper
            0xE8, 0xA9, 0xAA, 0x14, 0xFE, // call
            0x4C, 0x8B, 0x4C, 0x24, 0x68, // mov r9,[rsp+68h]
            0x4C, 0x8D, 0x44, 0x24, 0x20, // lea r8,[rsp+20h]
            0x48, 0x8B, 0x57, 0x10, // mov rdx,[rdi+10h]
            0x33, 0xC9, // xor ecx,ecx
            0x39, 0x8C, 0x24, 0x98, 0x00, 0x00, 0x00, // cmp [rsp+98h],ecx
            0x48, 0x89, 0x4C, 0x24, 0x30, // mov [rsp+30h],rcx
            0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],eax
            0x0F, 0x95, 0xC1, // setne cl
            0x8B, 0x84, 0x24, 0x90, 0x00, 0x00, 0x00, // mov eax,[rsp+90h]
            0x89, 0x4C, 0x24, 0x40, // mov [rsp+40h],ecx
            0x48, 0x8B, 0x4B, 0x18, // mov rcx,[rbx+18h]
            0x89, 0x44, 0x24, 0x3C, // mov [rsp+3Ch],eax
        ],
        at: 112,
        len: 8,
    },
    write_view: CodeSpot {
        run: 0x207_B3A0,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
            0x57, // push rdi
            0x48, 0x83, 0xEC, 0x60, // sub rsp,60h
            0x48, 0x8B, 0xDA, // mov rbx,rdx
            0x49, 0x8B, 0xF9, // mov rdi,r9
            0x48, 0x8D, 0x54, 0x24, 0x78, // lea rdx,[rsp+78h]
            0xE8, 0xB7, 0x9D, 0x0E, 0xFE, // call
            0x8B, 0x8C, 0x24, 0x90, 0x00, 0x00, 0x00, // mov ecx,[rsp+90h]
            0x33, 0xC0, // xor eax,eax
            0xC5, 0xF9, 0xEF, 0xC0, // vpxor xmm0,xmm0,xmm0
            0xC5, 0xFC, 0x11, 0x44, 0x24, 0x30, // vmovups [rsp+30h],ymm0
            0xC7, 0x44, 0x24, 0x34, 0x01, 0x00, 0x00, 0x00, // mov dword ptr [rsp+34h],1
            0x48, 0x89, 0x44, 0x24, 0x50, // mov [rsp+50h],rax
            0xC5, 0xF8, 0x77, // vzeroupper
            0xE8, 0x69, 0x9A, 0x14, 0xFE, // call
            0x48, 0x8B, 0x4B, 0x18, // mov rcx,[rbx+18h]
            0x4C, 0x8D, 0x4C, 0x24, 0x30, // lea r9,[rsp+30h]
            0x48, 0x8B, 0x57, 0x10, // mov rdx,[rdi+10h]
            0x89, 0x44, 0x24, 0x30, // mov [rsp+30h],eax
            0x8B, 0x84, 0x24, 0x98, 0x00, 0x00, 0x00, // mov eax,[rsp+98h]
            0x89, 0x44, 0x24, 0x40, // mov [rsp+40h],eax
            0x8B, 0x84, 0x24, 0xA0, 0x00, 0x00, 0x00, // mov eax,[rsp+0A0h]
            0x89, 0x44, 0x24, 0x44, // mov [rsp+44h],eax
        ],
        at: 94,
        len: 11,
    },
    copy: CodeSpot {
        run: 0x207_8260,
        bytes: &[
            0x48, 0x83, 0xEC, 0x38, // sub rsp,38h
            0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
            0x4D, 0x8B, 0xD9, // mov r11,r9
            0x4C, 0x8B, 0x4A, 0x10, // mov r9,[rdx+10h]
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0x49, 0x8B, 0x53, 0x10, // mov rdx,[r11+10h]
            0x4C, 0x8B, 0x50, 0x78, // mov r10,[rax+78h]
            0x48, 0x8B, 0x44, 0x24, 0x68, // mov rax,[rsp+68h]
            0x48, 0x89, 0x44, 0x24, 0x28, // mov [rsp+28h],rax
            0x4C, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],r8
            0x4C, 0x8B, 0x44, 0x24, 0x60, // mov r8,[rsp+60h]
        ],
        at: 41,
        len: 5,
    },
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};

    use super::*;
    use crate::shared::buffer_freeing;

    #[test]
    fn the_bytes_of_a_model_s_pieces_name_the_places_the_mod_uses() {
        for pieces in Version::ALL.into_iter().filter_map(Places::of) {
            let [vertices, indices] = &pieces.make;
            for spot in [vertices, indices, &pieces.new] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            assert_eq!(vertices.thunk, indices.thunk);
            // an object is made and given back at the size the mod makes it
            let size = u32::try_from(BUFFER_BYTES).unwrap().to_le_bytes();
            assert_eq!(pieces.new.bytes[1..5], size);
            assert_eq!(pieces.delete_bytes[1..5], size);
            let jump = pieces.delete_bytes[13..].first_chunk().unwrap();
            let thunk = jump_target(pieces.delete + 13, jump);
            assert_eq!(thunk, Some(pieces.delete_thunk));
            // the card's buffer is taken from the same place everywhere
            let resource = u8::try_from(BUFFER_RESOURCE).unwrap();
            assert_eq!(pieces.address_bytes[3], resource);
            for (filled, fill) in pieces.filled_bytes.iter().zip(&pieces.fill_bytes) {
                assert_eq!(filled[7], resource);
                assert_eq!(usize::from(filled[3]), LOAD_BUFFER);
                assert_eq!(displacement(fill, 3), Some(LOAD_PLACE));
            }
        }
    }

    #[test]
    fn the_freeing_the_mod_goes_in_front_of_looks_at_the_card_s_buffer() {
        for version in Version::ALL {
            if Places::of(version).is_some() {
                let freeing = buffer_freeing::places::Places::of(version).unwrap();
                assert_eq!(usize::from(freeing.bytes[23]), BUFFER_RESOURCE);
            }
        }
    }

    #[test]
    fn the_bytes_around_the_skeletons_name_their_size_and_what_is_replaced() {
        for skeletons in Version::ALL.into_iter().filter_map(Skeletons::of) {
            for spot in [&skeletons.ask, &skeletons.make] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            let ask = skeletons.ask.bytes;
            let bytes = displacement(ask, 2).unwrap() * displacement(ask, 8).unwrap();
            assert_eq!(u64::try_from(bytes).unwrap(), SKELETON_BYTES);
            let kind = displacement(&skeletons.kind_bytes, 3).unwrap();
            assert_eq!(u32::try_from(kind).unwrap(), SKELETON_KIND);
            // the instructions that give way are the last ones of each run
            for (spot, own) in [
                (
                    &skeletons.read_view,
                    &[0x48, 0x8B, 0x4B, 0x18, 0x89, 0x44, 0x24, 0x3C][..],
                ),
                (
                    &skeletons.write_view,
                    &[
                        0x8B, 0x84, 0x24, 0xA0, 0x00, 0x00, 0x00, 0x89, 0x44, 0x24, 0x44,
                    ],
                ),
                (&skeletons.copy, &[0x4C, 0x8B, 0x44, 0x24, 0x60]),
            ] {
                assert_eq!(&spot.bytes[spot.at..], own, "at {:#X}", spot.run);
                assert_eq!(spot.len, own.len(), "at {:#X}", spot.run);
            }
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
        assert!(Skeletons::of(Version::V0_10_2).is_some());
    }
}
