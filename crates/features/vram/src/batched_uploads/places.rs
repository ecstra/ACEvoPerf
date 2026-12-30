//! A texture that loads is given its places in the pool before its data
//! comes. One function of the game's hands them to the graphics driver, all
//! of one call at once.

use base::game_build::Version;
use engine::patch::{CallSpot, CodeSpot, Thunk};

pub struct Places {
    /// A loading thread's call, with the queue into `rcx`, the texture into
    /// `rdx`, the list of the pool's stretches into `r8`, the pool into `r9`
    /// and the list of the texture's regions behind them.
    pub load: CallSpot,
    /// The jump that stands at that call's thunk, and where it goes.
    pub thunk_bytes: [u8; 5],
    pub place: usize,
    pub place_bytes: [u8; 20],
    /// In there, how many tiles a stretch has, `mov eax,[rdi+..]`, and the
    /// way to the next, `add rdi,..`.
    pub stretch: usize,
    pub stretch_bytes: [u8; 3],
    pub next_stretch: usize,
    pub next_stretch_bytes: [u8; 4],
    /// What kind a stretch is, `mov eax,[rdi]`, and the kind for which the
    /// driver is told to leave as many tiles of the texture as they are,
    /// `cmp eax,2`, `jne`, `mov ebx,eax`.
    pub kind: usize,
    pub kind_bytes: [u8; 2],
    pub skipped: usize,
    pub skipped_bytes: [u8; 7],
    /// Where in a region its size starts, `lea rcx,[rax+..]`, whose first
    /// number is how many tiles it has, and the way to the next,
    /// `add rax,..`.
    pub region: usize,
    pub region_bytes: [u8; 4],
    pub next_region: usize,
    pub next_region_bytes: [u8; 4],
    /// Where the game has Direct3D make a texture without memory behind it,
    /// `mov rcx,rbx`, `call r10`, with the device in `rbx`, the description
    /// in `rdx`, its first state in `r8d`, a clear value in `r9`, and the id
    /// and the place for the answer on the stack.
    pub make: CodeSpot,
    /// The function every texture of a file is made through, which comes to
    /// the call above. It gets room for the texture into `rcx`, its name into
    /// `rdx`, its format and faces, and eleven values more on the stack.
    pub named: Thunk,
    /// The reading of such a name, `mov rsi,[rdx+..]`, `cmp [rdx+..],..`.
    pub name: (usize, &'static [u8]),
}

/// In a name, how many letters it has, and how many it has room for. They lie
/// at its start where the room is no more than `NAME_IN_PLACE`, and else a
/// pointer to them does.
pub const NAME_LENGTH: usize = 0x10;
pub const NAME_ROOM: usize = 0x18;
pub const NAME_IN_PLACE: usize = 0x0F;

/// The bytes of a stretch of the texture pool as tiles are placed, and where
/// in it how many tiles it has, a `u32`.
pub const STRETCH_BYTES: usize = 0x18;
pub const STRETCH_TILES: usize = 0x10;

/// What such a stretch starts with, a `u32`, where the driver is to leave as
/// many of the texture's tiles as they are.
pub const STRETCH_SKIPPED: u32 = 2;

/// The bytes of a region of the texture the tiles go to, and where in it how
/// many tiles it has, a `u32`.
pub const REGION_BYTES: usize = 0x20;
pub const REGION_TILES: usize = 0x10;

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }
}

static V0_10_2: Places = Places {
    load: CallSpot {
        run: 0x21A_ECBC,
        bytes: &[
            0x48, 0x8D, 0x83, 0x00, 0x01, 0x00, 0x00, // lea rax,[rbx+100h]
            0x4D, 0x8B, 0x8D, 0xB8, 0x00, 0x00, 0x00, // mov r9,[r13+0B8h]
            0x4C, 0x8D, 0x83, 0xE8, 0x00, 0x00, 0x00, // lea r8,[rbx+0E8h]
            0x49, 0x8D, 0x8D, 0xC0, 0x00, 0x00, 0x00, // lea rcx,[r13+0C0h]
            0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
            0x4D, 0x8B, 0x89, 0xB8, 0xD3, 0x00, 0x00, // mov r9,[r9+0D3B8h]
            0x48, 0x8B, 0x93, 0xE0, 0x00, 0x00, 0x00, // mov rdx,[rbx+0E0h]
            0xE8, 0x1F, 0xA7, 0xF2, 0xFD, // call
        ],
        call_at: 47,
        thunk: 0xD_940F,
    },
    thunk_bytes: [0xE9, 0x5C, 0xA5, 0xFA, 0x01],
    place: 0x208_3970,
    place_bytes: [
        0x4C, 0x89, 0x4C, 0x24, 0x20, 0x4C, 0x89, 0x44, 0x24, 0x18, 0x48, 0x89, 0x54, 0x24, 0x10,
        0x48, 0x89, 0x4C, 0x24, 0x08,
    ],
    stretch: 0x208_3BCF,
    stretch_bytes: [0x8B, 0x47, 0x10],
    next_stretch: 0x208_3BF4,
    next_stretch_bytes: [0x48, 0x83, 0xC7, 0x18],
    kind: 0x208_3B60,
    kind_bytes: [0x8B, 0x07],
    skipped: 0x208_3B73,
    skipped_bytes: [0x83, 0xF8, 0x02, 0x75, 0x04, 0x8B, 0xD8],
    region: 0x208_3AE4,
    region_bytes: [0x48, 0x8D, 0x48, 0x10],
    next_region: 0x208_3AC8,
    next_region_bytes: [0x48, 0x83, 0xC0, 0x20],
    make: CodeSpot {
        run: 0x207_AE55,
        bytes: &[
            0x48, 0x8B, 0x0B, // mov rcx,[rbx], the device's table
            0x4C, 0x8B, 0x91, 0xF0, 0x00, 0x00, 0x00, // mov r10,[rcx+0F0h]
            0x48, 0x89, 0x44, 0x24, 0x28, // mov [rsp+28h],rax, the place for it
            0x48, 0x8D, 0x15, 0x85, 0x03, 0x49, 0x01, // lea rdx,[..], the id
            0x48, 0x89, 0x54, 0x24, 0x20, // mov [rsp+20h],rdx
            0x45, 0x8B, 0xC4, // mov r8d,r12d, the state
            0x48, 0x8D, 0x54, 0x24, 0x58, // lea rdx,[rsp+58h], the description
            0x48, 0x8B, 0xCB, // mov rcx,rbx
            0x41, 0xFF, 0xD2, // call r10
            0x85, 0xC0, // test eax,eax
            0x0F, 0x88, 0xD4, 0x01, 0x00, 0x00, // js
        ],
        at: 35,
        len: 6,
    },
    named: Thunk {
        at: 0x1C_4324,
        jump: [0xE9, 0x67, 0x26, 0xCE, 0x01],
        function: 0x1EA_6990,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x18, // mov [rsp+18h],rbx
            0x55, // push rbp
            0x56, // push rsi
            0x57, // push rdi
            0x41, 0x54, // push r12
            0x41, 0x55, // push r13
            0x41, 0x56, // push r14
            0x41, 0x57, // push r15
            0x48, 0x81, 0xEC, 0x00, 0x01, 0x00, 0x00, // sub rsp,100h
        ],
    },
    name: (
        0x2AB_DEDA,
        &[
            0x48, 0x8B, 0x72, 0x10, // mov rsi,[rdx+10h]
            0x45, 0x33, 0xF6, // xor r14d,r14d
            0x48, 0x83, 0x7A, 0x18, 0x0F, // cmp qword ptr [rdx+18h],0Fh
            0x48, 0x8B, 0xDA, // mov rbx,rdx
            0x48, 0x8B, 0xF9, // mov rdi,rcx
            0x76, 0x08, // jbe
            0x48, 0x03, 0x32, // add rsi,[rdx]
        ],
    ),
};

#[cfg(test)]
mod tests {
    use std::mem::offset_of;

    use engine::patch::code::{displacement, jump_target};
    use engine::sys::d3d12::ID3d12DeviceVtbl;

    use super::*;

    #[test]
    fn a_texture_is_made_by_the_device_s_own_function() {
        for placing in Version::ALL.into_iter().filter_map(Places::of) {
            let make = &placing.make;
            let slot = displacement(make.bytes, 6).unwrap();
            assert_eq!(slot, offset_of!(ID3d12DeviceVtbl, create_reserved_resource));
            // the device into its register and the call
            let own = make.own().unwrap();
            assert_eq!(own, [0x48, 0x8B, 0xCB, 0x41, 0xFF, 0xD2]);
        }
    }

    #[test]
    fn a_texture_s_name_is_read_as_the_game_reads_it() {
        for placing in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(placing.named.goes_to(), Some(placing.named.function));
            let (_, bytes) = placing.name;
            for (at, own) in [(3, NAME_LENGTH), (10, NAME_ROOM), (11, NAME_IN_PLACE)] {
                assert_eq!(usize::from(bytes[at]), own);
            }
        }
    }

    #[test]
    fn the_bytes_of_the_tiles_placing_name_the_lists_the_mod_cuts() {
        for placing in Version::ALL.into_iter().filter_map(Places::of) {
            let load = &placing.load;
            assert_eq!(load.goes_to(), Some(load.thunk), "at {:#X}", load.run);
            let place = jump_target(load.thunk, &placing.thunk_bytes);
            assert_eq!(place, Some(placing.place));
            for (byte, own) in [
                (placing.stretch_bytes[2], STRETCH_TILES),
                (placing.next_stretch_bytes[3], STRETCH_BYTES),
                (placing.region_bytes[3], REGION_TILES),
                (placing.next_region_bytes[3], REGION_BYTES),
            ] {
                assert_eq!(usize::from(byte), own);
            }
            assert_eq!(u32::from(placing.skipped_bytes[2]), STRETCH_SKIPPED);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
