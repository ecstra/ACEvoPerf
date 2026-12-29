//! How the places of what a frame draws reach the card. Things drawn one by
//! one stand in lists, houses and plants are instances on the card.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The thunk to the taking of room for a finished list, with the list
    /// into `rdx`, the jump that stands there, and where it goes.
    pub list_thunk: usize,
    pub list_thunk_bytes: [u8; 5],
    pub list: usize,
    pub list_bytes: [u8; 28],
    /// In the writing of one thing, its step to the next, `imul r15,rax,..`,
    /// its mesh, `mov rax,[r15+rsi+..]`, its detail step,
    /// `mov eax,[r15+rdx+..]`, and the number of its place with the step to
    /// the next place, `movsxd rax,[r15+rax+..]`, `imul rcx,rax,..`.
    pub step: usize,
    pub step_bytes: [u8; 4],
    pub mesh: usize,
    pub mesh_bytes: [u8; 5],
    pub detail: usize,
    pub detail_bytes: [u8; 5],
    pub place: usize,
    pub place_bytes: [u8; 11],
    /// The list's places, `mov rdx,[rax+..]`, and a place's way to the one
    /// of the last frame, `add rdx,..`.
    pub places: usize,
    pub places_bytes: [u8; 4],
    pub last: usize,
    pub last_bytes: [u8; 4],
    /// The start of a frame's hand over to the emptying of the oldest upload
    /// buffer, the streaming object out of the renderer into `rcx`.
    pub empty: CallSpot,
    /// In the emptying, the count of frames, `mov rcx,[rdi+..]`, and the
    /// buffer it picks, `mov rcx,[rdi+rcx*8+..]`, `add rcx,..`.
    pub count: usize,
    pub count_bytes: [u8; 7],
    pub buffer: usize,
    pub buffer_bytes: [u8; 12],
    /// The reading of how much of a buffer is taken, `sub rsp,28h`,
    /// `add rcx,..`.
    pub taken: usize,
    pub taken_bytes: [u8; 8],
    /// The two writes of a thing's instances, with where they lie on the card
    /// at `rdx`, the instances in `r8`, their bytes in `r9` and the bytes
    /// before them on the stack.
    pub instances: [CallSpot; 2],
}

/// In the streaming object, the two buffers a frame's own values reach the
/// card in, by turns, and the pointer to the count of frames, an `i32` that
/// picks one by its last bit. In a buffer lies how many bytes of it are
/// taken, a `u64`.
pub const UPLOAD_BUFFERS: usize = 0x148;
pub const UPLOAD_COUNT: usize = 0x158;
pub const UPLOAD_TAKEN: usize = 0x20;

/// In a list of things drawn one by one, the start and the end of the things
/// and of their places.
pub const LIST_THINGS: usize = 0x00;
pub const LIST_PLACES: usize = 0x18;

/// In such a thing, the pointer to its mesh, the number of its place in the
/// list, an `i32`, and the step of its detail.
pub const THING_BYTES: usize = 0x78;
pub const THING_MESH: usize = 0x08;
pub const THING_PLACE: usize = 0x30;
pub const THING_DETAIL: usize = 0x58;

/// In a place, two matrices of 16 `f32` whose last rows are where the thing
/// is, the one of this frame and the one of the last.
pub const PLACE_BYTES: usize = 0x84;
pub const PLACE_LAST: usize = 0x40;
pub const PLACE_ROW: usize = 0x30;

/// In a mesh, the lowest and the highest corner of its box, three `f32` each.
pub const MESH_BOX: usize = 0x60;

/// The bytes of one instance on the card, which starts with where it is,
/// three `f32`.
pub const INSTANCE_BYTES: usize = 0x20;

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
    list_thunk: 0x13_64D9,
    list_thunk_bytes: [0xE9, 0x72, 0xB3, 0xE6, 0x01],
    list: 0x1FA_1850,
    list_bytes: [
        0x48, 0x89, 0x6C, 0x24, 0x20, // mov [rsp+20h],rbp
        0x57, 0x41, 0x54, 0x41, 0x57, // push rdi, r12, r15
        0x48, 0x83, 0xEC, 0x50, // sub rsp,50h
        0x4C, 0x8B, 0x42, 0x08, // mov r8,[rdx+8]
        0x48, 0xB8, 0x89, 0x88, 0x88, 0x88, 0x88, 0x88, 0x88, 0x88, // mov rax,..
    ],
    step: 0x1FE_F243,
    step_bytes: [0x4C, 0x6B, 0xF8, 0x78],
    mesh: 0x1FE_F24B,
    mesh_bytes: [0x49, 0x8B, 0x44, 0x37, 0x08],
    detail: 0x1FE_FFCD,
    detail_bytes: [0x41, 0x8B, 0x44, 0x17, 0x58],
    place: 0x1FE_FBE5,
    place_bytes: [
        0x49, 0x63, 0x44, 0x07, 0x30, 0x48, 0x69, 0xC8, 0x84, 0x00, 0x00,
    ],
    places: 0x1FE_FBFA,
    places_bytes: [0x48, 0x8B, 0x50, 0x18],
    last: 0x1FE_FC74,
    last_bytes: [0x48, 0x83, 0xC2, 0x40],
    empty: CallSpot {
        run: 0x1F1_C28A,
        bytes: &[
            0x48, 0x8B, 0x8F, 0x60, 0x01, 0x00, 0x00, // mov rcx,[rdi+160h]
            0xE8, 0x48, 0x3B, 0x29, 0xFE, // call
        ],
        call_at: 7,
        thunk: 0x1A_FDDE,
    },
    count: 0x1EA_10A6,
    count_bytes: [0x48, 0x8B, 0x8F, 0x58, 0x01, 0x00, 0x00],
    buffer: 0x1EA_10D1,
    buffer_bytes: [
        0x48, 0x8B, 0x8C, 0xCF, 0x48, 0x01, 0x00, 0x00, 0x48, 0x83, 0xC1, 0x10,
    ],
    taken: 0x2A8_0870,
    taken_bytes: [0x48, 0x83, 0xEC, 0x28, 0x48, 0x83, 0xC1, 0x10],
    instances: [
        CallSpot {
            run: 0x20E_E087,
            bytes: &[
                0x48, 0x8D, 0x51, 0x18, // lea rdx,[rcx+18h]
                0x48, 0xC7, 0x44, 0x24, 0x20, 0x20, 0x00, 0x00,
                0x00, // mov qword ptr [rsp+20h],20h
                0x48, 0x8B, 0x09, // mov rcx,[rcx]
                0xE8, 0x65, 0x59, 0xF8, 0xFD, // call
            ],
            call_at: 16,
            thunk: 0x7_3A01,
        },
        CallSpot {
            run: 0x20E_E0D1,
            bytes: &[
                0x48, 0x8D, 0x51, 0x18, // lea rdx,[rcx+18h]
                0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
                0x48, 0x8B, 0x09, // mov rcx,[rcx]
                0xE8, 0x1F, 0x59, 0xF8, 0xFD, // call
            ],
            call_at: 12,
            thunk: 0x7_3A01,
        },
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};
    use game::frame_end::places::FRAMES_STREAMING;

    use super::*;

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for drawn in Version::ALL.into_iter().filter_map(Places::of) {
            let [write_first, write_second] = &drawn.instances;
            for spot in [&drawn.empty, write_first, write_second] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            let list = jump_target(drawn.list_thunk, &drawn.list_thunk_bytes);
            assert_eq!(list, Some(drawn.list));
            for (byte, at) in [
                (drawn.step_bytes[3], THING_BYTES),
                (drawn.mesh_bytes[4], THING_MESH),
                (drawn.detail_bytes[4], THING_DETAIL),
                (drawn.place_bytes[4], THING_PLACE),
                (drawn.places_bytes[3], LIST_PLACES),
                (drawn.last_bytes[3], PLACE_LAST),
            ] {
                assert_eq!(usize::from(byte), at);
            }
            assert_eq!(usize::from(drawn.place_bytes[8]), PLACE_BYTES);
            assert_eq!(displacement(drawn.empty.bytes, 3), Some(FRAMES_STREAMING));
            assert_eq!(displacement(&drawn.count_bytes, 3), Some(UPLOAD_COUNT));
            assert_eq!(displacement(&drawn.buffer_bytes, 4), Some(UPLOAD_BUFFERS));
            let taken = usize::from(drawn.buffer_bytes[11]) + usize::from(drawn.taken_bytes[7]);
            assert_eq!(taken, UPLOAD_TAKEN);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
