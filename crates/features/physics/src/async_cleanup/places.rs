//! How the physics takes a group of solid shapes out of its world and then
//! deletes them one by one, outside of its own lock.

use base::game_build::Version;

pub struct Places {
    /// The going over the group for the second time.
    pub group: usize,
    pub group_bytes: [u8; 40],
    /// Where in it the shape at `rcx` is deleted by its own first function,
    /// `mov rax,[rcx]`, `mov edx,1`, `call [rax]`.
    pub delete_at: usize,
    /// In the taking out, whether a shape is in the world at all,
    /// `cmp byte ptr [rcx+..],0`.
    pub in_world: usize,
    pub in_world_bytes: [u8; 4],
}

/// In a group of solid shapes, whether it is in the physics' world, a
/// byte.
pub const SHAPE_IN_WORLD: usize = 0x40;

impl Places {
    /// How many bytes the deleting takes.
    pub const DELETE_LEN: usize = 10;

    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }
}

static V0_10_2: Places = Places {
    group: 0x12A_E26B,
    group_bytes: [
        0x48, 0x8B, 0x7E, 0x18, // mov rdi,[rsi+18h]
        0x48, 0x8B, 0x5E, 0x10, // mov rbx,[rsi+10h]
        0x48, 0x3B, 0xDF, // cmp rbx,rdi
        0x74, 0x1B, // je
        0x48, 0x8B, 0x0B, // mov rcx,[rbx]
        0x48, 0x85, 0xC9, // test rcx,rcx
        0x74, 0x0A, // je
        0x48, 0x8B, 0x01, // mov rax,[rcx]
        0xBA, 0x01, 0x00, 0x00, 0x00, // mov edx,1
        0xFF, 0x10, // call [rax]
        0x48, 0x83, 0xC3, 0x08, // add rbx,8
        0x48, 0x3B, 0xDF, // cmp rbx,rdi
        0x75, 0xE5, // jne
    ],
    delete_at: 21,
    in_world: 0x280_8486,
    in_world_bytes: [0x80, 0x79, 0x40, 0x00],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bytes_of_the_old_shapes_deleting_name_what_is_replaced() {
        for old in Version::ALL.into_iter().filter_map(Places::of) {
            let own = &old.group_bytes[old.delete_at..old.delete_at + Places::DELETE_LEN];
            assert_eq!(own, [0x48, 0x8B, 0x01, 0xBA, 1, 0, 0, 0, 0xFF, 0x10]);
            // both ways past it land right behind it, and the way back at the next shape
            let behind = old.delete_at + Places::DELETE_LEN;
            assert_eq!(old.delete_at + usize::from(old.group_bytes[20]), behind);
            let end = old.group_bytes.len();
            assert_eq!(end - usize::from(256 - u16::from(old.group_bytes[39])), 13);
            assert_eq!(usize::from(old.in_world_bytes[2]), SHAPE_IN_WORLD);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
