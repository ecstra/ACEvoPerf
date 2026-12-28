//! Where the game stops the whole world for a pause and lets it go on, and
//! where a frame of it stands for the menu's engine.

use super::{CallSpot, Thunk};

/// One function pauses the world and lets it go on, the physics, the
/// traffic, the sound and the recorder of replays together. The player's
/// going on calls it from a place of its own. The driving screen is asked for
/// at the same time, and a frame waits for the menu's engine while it builds
/// that.
pub struct WorldPause {
    /// The player goes on, with the platform object into `rcx` and a nought
    /// into `edx`.
    pub go_on: CallSpot,
    /// The function, whichever way it is called, with the platform object
    /// into `rcx` and whether the world is to stand into `dl`.
    pub set: Thunk,
    /// The end of a frame's waiting for the menu's engine, with what runs
    /// the game's jobs into `rcx` and the count of open ones into `rdx`.
    pub menu: CallSpot,
    /// The menu's engine says that a page has loaded, and the game counts
    /// the letters of its address, in `rcx`.
    pub loaded: CallSpot,
}

/// Where the platform object keeps what the mod reads.
pub mod layout {
    /// The physics' controller and the mode that is played, a pointer each.
    pub const PLATFORM_PHYSICS: usize = 0x1C0;
    pub const PLATFORM_MODE: usize = 0x11C8;
}

/// Of the 0.10.2 exe.
pub(super) const BUILD_0_10_2: WorldPause = WorldPause {
    go_on: CallSpot {
        run: 0x7D_90E2,
        bytes: &[
            0x48, 0x8D, 0x8F, 0xB0, 0x00, 0x00, 0x00, // lea rcx,[rdi+0B0h]
            0x33, 0xD2, // xor edx,edx
            0xE8, 0x34, 0xFC, 0x9A, 0xFF, // call
        ],
        call_at: 9,
        thunk: 0x18_8D24,
    },
    set: Thunk {
        at: 0x18_8D24,
        jump: [0xE9, 0x67, 0x8B, 0x22, 0x01],
        function: 0x13B_1890,
        bytes: &[
            0x40, 0x57, // push rdi
            0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
            0x48, 0x8B, 0x81, 0xD0, 0x11, 0x00, 0x00, // mov rax,[rcx+11D0h]
            0x48, 0x8B, 0xF9, // mov rdi,rcx
            0x88, 0x91, 0x90, 0x10, 0x00, 0x00, // mov [rcx+1090h],dl
            0x48, 0x85, 0xC0, // test rax,rax
            0x74, 0x06, // je
            0x88, 0x90, 0x68, 0x03, 0x00, 0x00, // mov [rax+368h],dl
            0x48, 0x8B, 0x81, 0xC8, 0x11, 0x00, 0x00, // mov rax,[rcx+11C8h]
            0x0F, 0xB6, 0x91, 0x90, 0x10, 0x00, 0x00, // movzx edx,byte ptr [rcx+1090h]
            0x88, 0x91, 0x60, 0x10, 0x00, 0x00, // mov [rcx+1060h],dl
            0x48, 0x8B, 0x88, 0xC8, 0x03, 0x00, 0x00, // mov rcx,[rax+3C8h]
            0x88, 0x91, 0x61, 0x0D, 0x00, 0x00, // mov [rcx+0D61h],dl
            0x48, 0x8B, 0x8F, 0xC8, 0x11, 0x00, 0x00, // mov rcx,[rdi+11C8h]
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0xFF, 0x50, 0x08, // call [rax+8], whether the mode's world can stand
            0x48, 0x8B, 0x8F, 0xC0, 0x01, 0x00, 0x00, // mov rcx,[rdi+1C0h]
        ],
    },
    menu: CallSpot {
        run: 0xE7_5783,
        bytes: &[
            0x48, 0x8B, 0x8B, 0xC0, 0x00, 0x00, 0x00, // mov rcx,[rbx+0C0h]
            0x48, 0x8D, 0x93, 0xC8, 0x00, 0x00, 0x00, // lea rdx,[rbx+0C8h]
            0xC5, 0xF8, 0x28, 0xF0, // vmovaps xmm6,xmm0
            0xE8, 0xCC, 0x40, 0x20, 0xFF, // call
        ],
        call_at: 18,
        thunk: 0x7_9866,
    },
    loaded: CallSpot {
        run: 0xE5_C69E,
        bytes: &[
            0x48, 0x8B, 0xCB, // mov rcx,rbx
            0xC6, 0x87, 0x11, 0x01, 0x00, 0x00, 0x01, // mov byte ptr [rdi+111h],1
            0xE8, 0xC5, 0xAF, 0x2E, 0x02, // call
        ],
        call_at: 10,
        thunk: 0x314_7672,
    },
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{BUILDS, PLATFORM_IN_CLIENT};

    fn places() -> Vec<&'static WorldPause> {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.world_pause.as_ref())
            .collect();
        assert!(!places.is_empty());
        places
    }

    fn number(bytes: &[u8], at: usize) -> i64 {
        i64::from(i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()))
    }

    #[test]
    fn each_call_and_the_thunk_go_where_they_are_said_to() {
        for place in places() {
            for spot in [&place.go_on, &place.menu, &place.loaded] {
                assert_eq!(spot.bytes[spot.call_at], 0xE8);
                assert_eq!(spot.call_at + 5, spot.bytes.len());
                let next = i64::try_from(spot.run + spot.call_at + 5).unwrap();
                let to = next + number(spot.bytes, spot.call_at + 1);
                assert_eq!(to, i64::try_from(spot.thunk).unwrap());
            }
            assert_eq!(place.go_on.thunk, place.set.at);
            assert_eq!(place.set.jump[0], 0xE9);
            let next = i64::try_from(place.set.at + 5).unwrap();
            let to = next + number(&place.set.jump, 1);
            assert_eq!(to, i64::try_from(place.set.function).unwrap());
        }
    }

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for place in places() {
            let at = |bytes: &[u8], at| usize::try_from(number(bytes, at)).unwrap();
            assert_eq!(at(place.go_on.bytes, 3), PLATFORM_IN_CLIENT);
            assert_eq!(at(place.set.bytes, 36), layout::PLATFORM_MODE);
            assert_eq!(at(place.set.bytes, 69), layout::PLATFORM_MODE);
            assert_eq!(at(place.set.bytes, 82), layout::PLATFORM_PHYSICS);
        }
    }
}
