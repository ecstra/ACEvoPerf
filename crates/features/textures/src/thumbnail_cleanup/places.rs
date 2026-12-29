//! The start of every load of a world and the game's own emptying of the
//! store it keeps the car selection's pictures in. The object both belong to
//! is the one that holds the platform object, called the client here.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The first call of the load, with the platform object into `rcx`,
    /// `PLATFORM_IN_CLIENT` into the client, and what is to be loaded into
    /// `r8`.
    pub load: CallSpot,
    /// The thunk to the emptying, which takes the client in `rcx`, and the
    /// jump that stands there.
    pub empty: usize,
    pub empty_bytes: [u8; 5],
    /// The emptying, which finds the menu's object by the two steps below
    /// and calls an entry of its table, `sub rsp,28h`, `call`,
    /// `mov rcx,[rax]`, `mov rdx,[rcx+..]`, `mov rcx,rax`, `add rsp,28h`,
    /// `jmp rdx`.
    pub code: usize,
    pub code_bytes: [u8; 29],
    /// The two steps, `mov rcx,[rcx+..]`, `jmp` and `mov rax,[rcx+..]`,
    /// `ret`.
    pub parts: usize,
    pub parts_bytes: [u8; 12],
    pub menu: usize,
    pub menu_bytes: [u8; 8],
    /// The table of the menu's object.
    pub table: usize,
    /// The entry the table has for it, `mov rcx,[rcx+..]`, `jmp`, and where
    /// that goes, `mov rcx,[rcx]`, `jmp`, the step to the interface object.
    pub entry: usize,
    pub entry_bytes: [u8; 12],
    pub interface: usize,
    pub interface_bytes: [u8; 8],
    /// Setting the count of the emptied store to none, `mov [rsi+..],rdi`.
    pub count: usize,
    pub count_bytes: [u8; 7],
    /// In the game's main loop, a call it makes in each frame, with the
    /// client into `rcx`.
    pub frame: CallSpot,
    /// Where the menu says which of its pages it shows, with the state it
    /// tells in `rdx`, `mov rcx,[rcx+..]` for the one the game keeps and a
    /// jump to its copying, and the thunk that jump goes to.
    pub state: usize,
    pub state_bytes: [u8; 12],
    pub state_thunk: usize,
    /// The first name in such a state, the page's, and its length,
    /// `mov rcx,[rcx+..]` and `mov rdx,[rcx+10h]`.
    pub menu_name: usize,
    pub menu_name_bytes: [u8; 11],
    /// Where the game loads the pictures of all car models, one after the
    /// other, with the client into `rcx` and what is to be loaded into `rdx`.
    pub picture: CallSpot,
}

/// The way from the client to the interface object, the client's pointer to
/// its parts, in those the one to the menu's object, and in that the one to a
/// holder that starts with the interface object's.
pub const CLIENT_PARTS: usize = 0xA8;
pub const PARTS_MENU: usize = 0x100;
pub const MENU_HOLDER: usize = 0xA8;

/// In the state the menu tells of itself, the pointer to the name of the page
/// it shows, a string of Microsoft's C++ library.
pub const STATE_MENU: usize = 0x98;

/// In such a string, its length, one `u64`, with the room it has behind. Up
/// to fifteen bytes stand in the string itself, and it starts with the
/// pointer to them where the room is larger.
pub const STRING_LENGTH: usize = 0x10;
pub const STRING_OWN_ROOM: u64 = 15;

/// In the interface object, how many pictures the game's store has, one for
/// each car model since the car selection was opened.
pub const CAR_PICTURES: usize = 0x588;

/// The name of the menu's page with the map of free roam.
pub const MAP_PAGE: [u8; 12] = *b"freeroam-map";

impl Places {
    /// Where in `state_bytes` the jump stands.
    pub const STATE_JUMP: usize = 7;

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
        run: 0x7D_CD61,
        bytes: &[
            0x48, 0x81, 0xC1, 0xB0, 0x00, 0x00, 0x00, // add rcx,0B0h
            0x4C, 0x8B, 0xC6, // mov r8,rsi
            0xE8, 0x46, 0x2B, 0x84, 0xFF, // call
        ],
        call_at: 10,
        thunk: 0x1_F8B6,
    },
    empty: 0x18_54A3,
    empty_bytes: [0xE9, 0x18, 0x20, 0x65, 0x00],
    code: 0x7D_74C0,
    code_bytes: [
        0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
        0xE8, 0xA7, 0x68, 0x9A, 0xFF, // call
        0x48, 0x8B, 0x08, // mov rcx,[rax]
        0x48, 0x8B, 0x91, 0x98, 0x00, 0x00, 0x00, // mov rdx,[rcx+98h]
        0x48, 0x8B, 0xC8, // mov rcx,rax
        0x48, 0x83, 0xC4, 0x28, // add rsp,28h
        0x48, 0xFF, 0xE2, // jmp rdx
    ],
    parts: 0x7C_D650,
    parts_bytes: [
        0x48, 0x8B, 0x89, 0xA8, 0x00, 0x00, 0x00, 0xE9, 0xB1, 0xBA, 0x8B, 0xFF,
    ],
    menu: 0x70_AE50,
    menu_bytes: [0x48, 0x8B, 0x81, 0x00, 0x01, 0x00, 0x00, 0xC3],
    table: 0x34B_C6F0,
    entry: 0x87_E580,
    entry_bytes: [
        0x48, 0x8B, 0x89, 0xA8, 0x00, 0x00, 0x00, 0xE9, 0x37, 0x96, 0x7B, 0xFF,
    ],
    interface: 0xE7_2290,
    interface_bytes: [0x48, 0x8B, 0x09, 0xE9, 0xE9, 0xF5, 0x2A, 0xFF],
    count: 0xE7_230C,
    count_bytes: [0x48, 0x89, 0xBE, 0x88, 0x05, 0x00, 0x00],
    frame: CallSpot {
        run: 0x79_E39E,
        bytes: &[
            0x4C, 0x8D, 0x45, 0xB0, // lea r8,[rbp-50h]
            0x48, 0x8D, 0x54, 0x24, 0x58, // lea rdx,[rsp+58h]
            0x49, 0x8B, 0xCE, // mov rcx,r14
            0xE8, 0x9E, 0x43, 0x9A, 0xFF, // call
        ],
        call_at: 12,
        thunk: 0x14_274D,
    },
    state: 0x88_1DD0,
    state_bytes: [
        0x48, 0x8B, 0x89, 0x70, 0x03, 0x00, 0x00, // mov rcx,[rcx+370h]
        0xE9, 0xAA, 0x81, 0x7B, 0xFF, // jmp
    ],
    state_thunk: 0x3_9F86,
    menu_name: 0x117_C37F,
    menu_name_bytes: [
        0x48, 0x8B, 0x89, 0x98, 0x00, 0x00, 0x00, // mov rcx,[rcx+98h]
        0x48, 0x8B, 0x51, 0x10, // mov rdx,[rcx+10h]
    ],
    picture: CallSpot {
        run: 0x7D_67A0,
        bytes: &[
            0x48, 0x8B, 0x13, // mov rdx,[rbx]
            0x48, 0x8B, 0xCE, // mov rcx,rsi
            0xE8, 0xB1, 0xCD, 0x83, 0xFF, // call
        ],
        call_at: 6,
        thunk: 0x1_355C,
    },
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};
    use game::layout::PLATFORM_IN_CLIENT;

    use super::*;

    #[test]
    fn the_bytes_name_the_way_to_the_store() {
        for store in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(store.load.goes_to(), Some(store.load.thunk));
            assert_eq!(displacement(store.load.bytes, 3), Some(PLATFORM_IN_CLIENT));
            let code = jump_target(store.empty, &store.empty_bytes);
            assert_eq!(code, Some(store.code));
            assert_eq!(displacement(&store.parts_bytes, 3), Some(CLIENT_PARTS));
            assert_eq!(displacement(&store.menu_bytes, 3), Some(PARTS_MENU));
            assert_eq!(displacement(&store.entry_bytes, 3), Some(MENU_HOLDER));
            assert_eq!(displacement(&store.count_bytes, 3), Some(CAR_PICTURES));
            for spot in [&store.frame, &store.picture] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            // the state's jump is the last of its bytes and goes to its thunk
            let jump = store.state_bytes[Places::STATE_JUMP..].try_into().unwrap();
            let to = jump_target(store.state + Places::STATE_JUMP, &jump);
            assert_eq!(to, Some(store.state_thunk));
            assert_eq!(displacement(&store.menu_name_bytes, 3), Some(STATE_MENU));
            assert_eq!(usize::from(store.menu_name_bytes[10]), STRING_LENGTH);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
