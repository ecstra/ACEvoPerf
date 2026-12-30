//! Where the game asks something of the queue it draws with and of its swap
//! chain, and what else has its place between two frames.

use base::game_build::Version;
use engine::patch::{CodeSpot, Thunk};

pub struct Places {
    /// The queue gets command lists. The queue is in `rcx`, the lists lie at
    /// `rdi` and their number is in `ebx`. What gives way is
    /// `mov r8,rdi`, `mov edx,ebx`, `call [rax+..]`.
    pub lists: CodeSpot,
    /// The queue sets a fence, and it waits for one. The queue is in `rcx`,
    /// the holder of the fence in `rdx` and the value in `r8`. What gives way
    /// is `mov rdx,[rdx]`, `call [rax+..]`.
    pub signal: CodeSpot,
    pub wait: CodeSpot,
    /// The swap chain shows its picture, with the chain in `rcx`, the
    /// interval in `edx` and the flags in `r8d`. What gives way is
    /// `mov rax,[rcx]`, `call [rax+..]`.
    pub picture: CodeSpot,
    /// The number of the picture that is drawn, from the chain's holder in
    /// `rcx`.
    pub number: Thunk,
    /// A mark in the frame for Reflex, with its kind in `ecx` and the frame
    /// in `rdx`.
    pub mark: Thunk,
    /// DLSS works on a picture, five arguments, handed on as they come.
    pub evaluate: Thunk,
    /// Memory is mapped into a texture, with the queue's holder in `rcx` and
    /// four more.
    pub map: Thunk,
    /// A headset gets a picture back, and it gets the frame, with two
    /// arguments each.
    pub release: Thunk,
    pub headset: Thunk,
}

/// What puts the arguments of `lists` where a call takes them, `mov r8,rdi`,
/// `mov edx,ebx`. It goes in front of the jump to the mod.
pub const LISTS_ARGUMENTS: [u8; 5] = [0x4C, 0x8B, 0xC7, 0x8B, 0xD3];

/// The marks that belong to what is handed over, by Streamline's numbers. The
/// last list is on its way, and the picture is about to be shown and was.
pub const MARKS_IN_LINE: [u32; 3] = [3, 4, 5];

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }

    pub fn spots(&self) -> [&CodeSpot; 4] {
        [&self.lists, &self.signal, &self.wait, &self.picture]
    }

    pub fn thunks(&self) -> [&Thunk; 6] {
        [
            &self.number,
            &self.mark,
            &self.evaluate,
            &self.map,
            &self.release,
            &self.headset,
        ]
    }
}

static V0_10_2: Places = Places {
    lists: CodeSpot {
        run: 0x207_D315,
        bytes: &[
            0x49, 0x8B, 0x4C, 0x24, 0x08, // mov rcx,[r12+8]
            0x48, 0x85, 0xC9, // test rcx,rcx
            0x75, 0x04, // jne
            0x49, 0x8B, 0x0C, 0x24, // mov rcx,[r12]
            0x48, 0x2B, 0xDF, // sub rbx,rdi
            0x48, 0xC1, 0xFB, 0x03, // sar rbx,3
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0x4C, 0x8B, 0xC7, // mov r8,rdi
            0x8B, 0xD3, // mov edx,ebx
            0xFF, 0x50, 0x50, // call [rax+50h]
            0x90, // nop
        ],
        at: 24,
        len: 8,
    },
    signal: CodeSpot {
        run: 0x208_90AB,
        bytes: &[
            0x48, 0x8B, 0xD9, // mov rbx,rcx
            0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
            0x48, 0x85, 0xC9, // test rcx,rcx
            0x75, 0x03, // jne
            0x48, 0x8B, 0x0B, // mov rcx,[rbx]
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0x48, 0x8B, 0x12, // mov rdx,[rdx]
            0xFF, 0x50, 0x70, // call [rax+70h]
            0x85, 0xC0, // test eax,eax
            0x78, 0x19, // js
        ],
        at: 18,
        len: 6,
    },
    wait: CodeSpot {
        run: 0x208_9ABB,
        bytes: &[
            0x48, 0x8B, 0xD9, // mov rbx,rcx
            0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
            0x48, 0x85, 0xC9, // test rcx,rcx
            0x75, 0x03, // jne
            0x48, 0x8B, 0x0B, // mov rcx,[rbx]
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0x48, 0x8B, 0x12, // mov rdx,[rdx]
            0xFF, 0x50, 0x78, // call [rax+78h]
            0x85, 0xC0, // test eax,eax
            0x78, 0x19, // js
        ],
        at: 18,
        len: 6,
    },
    picture: CodeSpot {
        run: 0x208_4D8E,
        bytes: &[
            0x48, 0x8B, 0x4B, 0x28, // mov rcx,[rbx+28h]
            0x48, 0x85, 0xC9, // test rcx,rcx
            0x75, 0x04, // jne
            0x48, 0x8B, 0x4B, 0x20, // mov rcx,[rbx+20h]
            0x44, 0x8B, 0xC2, // mov r8d,edx
            0x41, 0x83, 0xF0, 0x01, // xor r8d,1
            0x41, 0xC1, 0xE0, 0x09, // shl r8d,9
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0xFF, 0x50, 0x40, // call [rax+40h]
            0x8B, 0xF8, // mov edi,eax
            0x85, 0xC0, // test eax,eax
        ],
        at: 24,
        len: 6,
    },
    number: Thunk {
        at: 0x5_0C86,
        jump: [0xE9, 0xD5, 0xE9, 0x02, 0x02],
        function: 0x207_F660,
        bytes: &[
            0x48, 0x8B, 0xC1, // mov rax,rcx
            0x48, 0x8B, 0x49, 0x28, // mov rcx,[rcx+28h]
            0x48, 0x85, 0xC9, // test rcx,rcx
            0x75, 0x04, // jne
            0x48, 0x8B, 0x48, 0x20, // mov rcx,[rax+20h]
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0x48, 0xFF, 0xA0, 0x20, 0x01, 0x00, 0x00, // jmp [rax+120h]
        ],
    },
    mark: Thunk {
        at: 0x10_65EF,
        jump: [0xE9, 0xBC, 0xF2, 0xDF, 0x01],
        function: 0x1F0_58B0,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
            0x57, // push rdi
            0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
            0x48, 0x8B, 0x05, 0x9F, 0x51, 0x32, 0x05, // mov rax,[slPCLSetMarker]
            0x48, 0x8B, 0xDA, // mov rbx,rdx
            0x8B, 0xF9, // mov edi,ecx
            0x48, 0x85, 0xC0, // test rax,rax
        ],
    },
    evaluate: Thunk {
        at: 0x19_5204,
        jump: [0xE9, 0x57, 0x1B, 0xD7, 0x01],
        function: 0x1F0_6D60,
        bytes: &[
            0x4C, 0x8B, 0x15, 0x51, 0x3C, 0x32, 0x05, // mov r10,[slEvaluateFeature]
            0x4D, 0x85, 0xD2, // test r10,r10
            0x74, 0x03, // je
            0x49, 0xFF, 0xE2, // jmp r10
        ],
    },
    map: Thunk {
        at: 0xD_940F,
        jump: [0xE9, 0x5C, 0xA5, 0xFA, 0x01],
        function: 0x208_3970,
        bytes: &[
            0x4C, 0x89, 0x4C, 0x24, 0x20, // mov [rsp+20h],r9
            0x4C, 0x89, 0x44, 0x24, 0x18, // mov [rsp+18h],r8
            0x48, 0x89, 0x54, 0x24, 0x10, // mov [rsp+10h],rdx
            0x48, 0x89, 0x4C, 0x24, 0x08, // mov [rsp+8],rcx
            0x55, 0x53, 0x56, 0x57, // push rbp, rbx, rsi, rdi
        ],
    },
    release: Thunk {
        at: 0x4_2532,
        jump: [0xE9, 0x99, 0x98, 0x26, 0x02],
        function: 0x22A_BDD0,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x18, // mov [rsp+18h],rbx
            0x57, // push rdi
            0x48, 0x81, 0xEC, 0xB0, 0x00, 0x00, 0x00, // sub rsp,B0h
            0x48, 0x8B, 0x05, 0xDC, 0x64, 0x4D, 0x04, // mov rax,[the stack's guard]
        ],
    },
    headset: Thunk {
        at: 0x11_0FD1,
        jump: [0xE9, 0xBA, 0x9D, 0x19, 0x02],
        function: 0x22A_AD90,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x18, // mov [rsp+18h],rbx
            0x57, // push rdi
            0x48, 0x81, 0xEC, 0xB0, 0x00, 0x00, 0x00, // sub rsp,B0h
            0x48, 0x8B, 0x05, 0x1C, 0x75, 0x4D, 0x04, // mov rax,[the stack's guard]
        ],
    },
};

#[cfg(test)]
mod tests {
    use std::mem::offset_of;

    use engine::patch::code::displacement;
    use engine::sys::d3d12::ID3d12CommandQueueVtbl;
    use engine::sys::dxgi::{CURRENT_PICTURE_SLOT, IDxgiSwapChain3Vtbl};
    use game::frame_end::places::CHAIN_HOLDER;
    use game::layout::QUEUE_HOLDER;

    use super::*;

    #[test]
    fn each_thunk_goes_to_its_function() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            for thunk in places.thunks() {
                assert_eq!(thunk.goes_to(), Some(thunk.function));
            }
        }
    }

    #[test]
    fn each_call_that_gives_way_is_the_one_the_mod_makes_instead() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            let slots = [
                offset_of!(ID3d12CommandQueueVtbl, execute_command_lists),
                offset_of!(ID3d12CommandQueueVtbl, signal),
                offset_of!(ID3d12CommandQueueVtbl, wait),
                offset_of!(IDxgiSwapChain3Vtbl, present),
            ];
            for (spot, slot) in places.spots().into_iter().zip(slots) {
                let own = spot.own().unwrap();
                let [.., call, register, by] = *own else {
                    panic!("no call in {own:X?}");
                };
                assert_eq!([call, register], [0xFF, 0x50]);
                assert_eq!(usize::from(by), slot);
                // what is left of it is `call`, five bytes long
                assert!(own.len() >= 5);
            }
        }
    }

    #[test]
    fn the_mod_puts_the_same_arguments_there() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            let own = places.lists.own().unwrap();
            assert_eq!(own[..LISTS_ARGUMENTS.len()], LISTS_ARGUMENTS);
            // the fence comes out of its holder
            for spot in [&places.signal, &places.wait] {
                assert_eq!(spot.own().unwrap()[..3], [0x48, 0x8B, 0x12]);
            }
            // and nothing but the chain's own functions was fetched before
            assert_eq!(places.picture.own().unwrap()[..3], [0x48, 0x8B, 0x01]);
        }
    }

    #[test]
    fn the_queue_and_the_chain_come_out_of_the_holders_the_mod_reads() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(QUEUE_HOLDER[1], usize::from(places.lists.bytes[4]));
            for spot in [&places.signal, &places.wait] {
                assert_eq!(QUEUE_HOLDER[1], usize::from(spot.bytes[6]));
            }
            let picture = places.picture.bytes;
            let holder = [usize::from(picture[12]), usize::from(picture[3])];
            assert_eq!(CHAIN_HOLDER, holder);
            let number = places.number.bytes;
            assert_eq!(displacement(number, 22), Some(CURRENT_PICTURE_SLOT * 8));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
