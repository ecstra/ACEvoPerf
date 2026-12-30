//! Where the physics engine holds a shape, such as a tyre's ray, against a
//! field of heights. One function goes over the planes the shape may touch,
//! has what it finds on each written into a list, and reads it back from
//! there. The list lies in the field's own data, one for all threads.

use base::game_build::Version;
use engine::patch::CodeSpot;

pub struct Places {
    /// The function takes the list's place, `mov rax,[r13+98h]`, the field's
    /// data, `add rax,98h`, which gives way, and `mov [rbp-80h],rax`, from
    /// where all of it reads the place again.
    pub list: CodeSpot,
    /// How many finds it asks for at most on one plane, the low half of a
    /// word, `and r13d,0FFFF000Ah`, `or r13d,0Ah`.
    pub most: (usize, &'static [u8]),
    /// How many bytes each has, `mov dword ptr [rsp+20h],60h`.
    pub each: (usize, &'static [u8]),
}

/// Where the list lies in the data of a field of heights, and its bytes, ten
/// finds of 60h each.
pub const LIST: usize = 0x98;
pub const LIST_BYTES: usize = 10 * 0x60;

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
    list: CodeSpot {
        run: 0x283_BBA1,
        bytes: &[
            0x4C, 0x8B, 0x6D, 0x88, // mov r13,[rbp-78h]
            0x49, 0x8B, 0x85, 0x98, 0x00, 0x00, 0x00, // mov rax,[r13+98h]
            0x48, 0x05, 0x98, 0x00, 0x00, 0x00, // add rax,98h
            0x48, 0x89, 0x45, 0x80, // mov [rbp-80h],rax
            0x49, 0x8B, 0xCD, // mov rcx,r13
        ],
        at: 11,
        len: 6,
    },
    most: (
        0x283_C4F8,
        &[
            0x41, 0x81, 0xE5, 0x0A, 0x00, 0xFF, 0xFF, // and r13d,0FFFF000Ah
            0x41, 0x83, 0xCD, 0x0A, // or r13d,0Ah
        ],
    ),
    each: (
        0x283_C559,
        &[0xC7, 0x44, 0x24, 0x20, 0x60, 0x00, 0x00, 0x00], // mov dword ptr [rsp+20h],60h
    ),
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;

    use super::*;

    #[test]
    fn the_bytes_name_the_list_and_how_long_it_is() {
        for ground in Version::ALL.into_iter().filter_map(Places::of) {
            let own = ground.list.own().unwrap();
            assert_eq!(own.split_at(2).0, [0x48, 0x05]);
            assert_eq!(displacement(own, 2), Some(LIST));
            let (most, each) = (ground.most.1[10], ground.each.1[4]);
            assert_eq!(usize::from(most) * usize::from(each), LIST_BYTES);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
