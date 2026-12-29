//! Where the game works with the values of the ground's materials.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The setting of the ground's own values, once a frame, with the values
    /// object into `rcx` and `GROUND_VALUES` of the ground into `rdx`.
    pub set: CallSpot,
    /// Reading the start and the end of the ground's list of materials,
    /// `mov rcx,[r12+..]`, `mov rax,[r12+..]`.
    pub list: usize,
    pub list_bytes: [u8; 16],
    /// The look for a material's values by their place in the shader, from
    /// `mov rax,[rcx+..]`, `mov r8,[rcx+..]` to `cmp [rcx+..],edx`.
    pub find: usize,
    pub find_bytes: [u8; 22],
    /// Handing a material's values on to the card, with the place on the card
    /// into `rdx`, the values into `r8` and their length into `r9`.
    pub upload: CallSpot,
}

/// In the ground, its own values, and the start and the end of its list of
/// materials, two pointers each, the first to the material.
pub const GROUND_VALUES: usize = 0xF8;
pub const GROUND_MATERIALS: usize = 0x540;

/// In a material, the start and the end of its values, one object for each
/// place in the shader and two pointers each, the first to it.
pub const MATERIAL_VALUES: usize = 0x60;

/// In such an object, its length in bytes and its place in the shader, both
/// an `i32`, the pointer to the game's own copy of the values and the one to
/// what they are on the card.
pub const VALUES_LENGTH: usize = 0x08;
pub const VALUES_PLACE: usize = 0x0C;
pub const VALUES_COPY: usize = 0x10;
pub const VALUES_ON_CARD: usize = 0x18;

/// In what they are on the card, where they lie in the memory all materials
/// share, a `u64`, all ones where they have no room there.
pub const ON_CARD_AT: usize = 0x10;

/// The place in the shader of the values a ground material is drawn with, and
/// among them the eight numbers of its textures, an `i32` each, from the
/// ground's pixel shader.
pub const GROUND_MATERIAL_PLACE: u32 = 4;
pub const GROUND_MATERIAL_TEXTURES: usize = 168;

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
    set: CallSpot {
        run: 0xCA_2C78,
        bytes: &[
            0x49, 0x8D, 0x94, 0x24, 0xF8, 0x00, 0x00, 0x00, // lea rdx,[r12+0F8h]
            0x41, 0xB9, 0x40, 0x03, 0x00, 0x00, // mov r9d,340h
            0x45, 0x33, 0xC0, // xor r8d,r8d
            0x48, 0x8B, 0xC8, // mov rcx,rax
            0xE8, 0xCB, 0x34, 0x51, 0xFF, // call
        ],
        call_at: 20,
        thunk: 0x1B_615C,
    },
    list: 0xCA_2C09,
    list_bytes: [
        0x49, 0x8B, 0x8C, 0x24, 0x40, 0x05, 0x00, 0x00, 0x49, 0x8B, 0x84, 0x24, 0x48, 0x05, 0x00,
        0x00,
    ],
    find: 0x209_AE20,
    find_bytes: [
        0x48, 0x8B, 0x41, 0x60, 0x4C, 0x8B, 0x41, 0x68, 0x49, 0x3B, 0xC0, 0x74, 0x14, 0x0F, 0x1F,
        0x00, 0x48, 0x8B, 0x08, 0x39, 0x51, 0x0C,
    ],
    upload: CallSpot {
        run: 0x213_C864,
        bytes: &[
            0x48, 0x8B, 0x41, 0x18, // mov rax,[rcx+18h], what it is on the card
            0x48, 0x85, 0xC0, // test rax,rax
            0x74, 0x1D, // je
            0x4C, 0x63, 0x49, 0x08, // movsxd r9,dword ptr [rcx+8], the length
            0x48, 0x8D, 0x50, 0x10, // lea rdx,[rax+10h], the place
            0x4C, 0x8B, 0x41, 0x10, // mov r8,[rcx+10h], the values
            0x48, 0x8B, 0x08, // mov rcx,[rax]
            0x48, 0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00, 0x00, // mov qword ptr [rsp+20h],0
            0xE8, 0x77, 0x71, 0xF3, 0xFD, // call
        ],
        call_at: 33,
        thunk: 0x7_3A01,
    },
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;

    use super::*;

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for ground in Version::ALL.into_iter().filter_map(Places::of) {
            for spot in [&ground.set, &ground.upload] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            assert_eq!(displacement(ground.set.bytes, 4), Some(GROUND_VALUES));
            assert_eq!(displacement(&ground.list_bytes, 4), Some(GROUND_MATERIALS));
            assert_eq!(
                displacement(&ground.list_bytes, 12),
                Some(GROUND_MATERIALS + 8)
            );
            let find = &ground.find_bytes;
            assert_eq!(usize::from(find[3]), MATERIAL_VALUES);
            assert_eq!(usize::from(find[7]), MATERIAL_VALUES + 8);
            assert_eq!(usize::from(find[21]), VALUES_PLACE);
            let upload = ground.upload.bytes;
            assert_eq!(usize::from(upload[3]), VALUES_ON_CARD);
            assert_eq!(usize::from(upload[12]), VALUES_LENGTH);
            assert_eq!(usize::from(upload[16]), ON_CARD_AT);
            assert_eq!(usize::from(upload[20]), VALUES_COPY);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
