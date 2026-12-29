//! The step of the menus, the HUD and the car's displays once a frame, and
//! the reads that name where their pictures are kept.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The three calls of the step, each with the interface object into
    /// `rcx`. Which of them runs depends on how the frame was started.
    pub steps: [CallSpot; 3],
    /// Putting the resource handler into the interface object,
    /// `mov [rbx+..],rax`.
    pub handler: usize,
    pub handler_bytes: [u8; 7],
    /// Taking the engine out of the interface object, `mov rcx,[rbp+..]`.
    pub engine: usize,
    pub engine_bytes: [u8; 7],
    /// In the handler, taking the two lists of pictures that still load,
    /// `mov rax,[r12+..]`.
    pub waiting: [usize; 2],
    pub waiting_bytes: [[u8; 8]; 2],
    /// Counting a picture handed to the engine, `inc qword ptr [r12+..]`.
    pub handed: usize,
    pub handed_bytes: [u8; 8],
}

/// In the interface object, the pointers to the handler that answers what the
/// menu's pages ask for and to the engine that shows them.
pub const MENU_HANDLER: usize = 0xE8;
pub const MENU_ENGINE: usize = 0xF8;

/// In the handler, the list of the pictures handed to the engine and not
/// given back yet and the two lists of those that still load. Each is a
/// `std::list`, the pointer to its head and right behind it its length.
pub const HANDLER_HANDED: usize = 0xA0;
pub const HANDLER_WAITING: [usize; 2] = [0x168, 0x178];

/// In a place of the list of the handed ones, the pointer to the texture.
pub const HANDED_TEXTURE: usize = 0x10;

/// In the engine, its store of pictures, read from the one stamped
/// `0x675439C7`. In the store lie how many it knows by their number and by
/// their address, its four limits for unused ones, which are `UNUSED_LIMITS`
/// in the game, how many are unused and their bytes.
pub const ENGINE_PICTURES: usize = 0x2B0;
pub const PICTURES_NUMBERED: usize = 0x20;
pub const PICTURES_NAMED: usize = 0x68;
pub const PICTURES_LIMITS: usize = 0x38;
pub const PICTURES_UNUSED: usize = 0xE8;
pub const PICTURES_UNUSED_BYTES: usize = 0x100;

/// The most unused pictures and bytes before the engine drops some, 1,024 and
/// 32 MB, and what it goes down to, 256 and 8 MB, as the game sets them from
/// `0xE7A52E` on.
pub const UNUSED_LIMITS: [u32; 4] = [0x400, 0x200_0000, 0x100, 0x80_0000];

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
    steps: [
        CallSpot {
            run: 0xE4_5D79,
            bytes: &[
                0x48, 0x8B, 0x0F, // mov rcx,[rdi], the interface object
                0x4C, 0x8D, 0x87, 0x68, 0x02, 0x00, 0x00, // lea r8,[rdi+268h]
                0xE8, 0x84, 0xDC, 0x21, 0xFF, // call
            ],
            call_at: 10,
            thunk: 0x6_3A0C,
        },
        CallSpot {
            run: 0xE5_8259,
            bytes: &[
                0x48, 0x8B, 0x0F, // mov rcx,[rdi], the interface object
                0x4C, 0x8D, 0x87, 0x68, 0x02, 0x00, 0x00, // lea r8,[rdi+268h]
                0xE8, 0xA4, 0xB7, 0x20, 0xFF, // call
            ],
            call_at: 10,
            thunk: 0x6_3A0C,
        },
        CallSpot {
            run: 0xE6_4C2B,
            bytes: &[
                0x48, 0x8B, 0x4F, 0x08, // mov rcx,[rdi+8], the interface object
                0x4C, 0x8D, 0x87, 0x70, 0x02, 0x00, 0x00, // lea r8,[rdi+270h]
                0xE8, 0xD1, 0xED, 0x1F, 0xFF, // call
            ],
            call_at: 11,
            thunk: 0x6_3A0C,
        },
    ],
    handler: 0xE7_A4FA,
    handler_bytes: [0x48, 0x89, 0x83, 0xE8, 0x00, 0x00, 0x00],
    engine: 0xE6_FEA0,
    engine_bytes: [0x48, 0x8B, 0x8D, 0xF8, 0x00, 0x00, 0x00],
    waiting: [0xE7_7652, 0xE7_7A3A],
    waiting_bytes: [
        [0x49, 0x8B, 0x84, 0x24, 0x68, 0x01, 0x00, 0x00],
        [0x49, 0x8B, 0x84, 0x24, 0x78, 0x01, 0x00, 0x00],
    ],
    handed: 0xE7_7968,
    handed_bytes: [0x49, 0xFF, 0x84, 0x24, 0xA8, 0x00, 0x00, 0x00],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;

    use super::*;

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for menu in Version::ALL.into_iter().filter_map(Places::of) {
            for step in &menu.steps {
                assert_eq!(step.goes_to(), Some(step.thunk));
            }
            assert_eq!(displacement(&menu.handler_bytes, 3), Some(MENU_HANDLER));
            assert_eq!(displacement(&menu.engine_bytes, 3), Some(MENU_ENGINE));
            for (bytes, list) in menu.waiting_bytes.iter().zip(HANDLER_WAITING) {
                assert_eq!(displacement(bytes, 4), Some(list));
            }
            assert_eq!(
                displacement(&menu.handed_bytes, 4),
                Some(HANDLER_HANDED + 8)
            );
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
