//! Once a frame a job lays out the free roam ground, and drops each square
//! that is no longer near.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The deleting of what a square holds, which goes into `rcx`, right
    /// after the square left the list of all.
    pub drop: CallSpot,
    /// The jump that stands at that call's thunk, and the function. It gives
    /// up the square's share of its file first, `mov rdi,[rcx+0A0h]`, and
    /// passes over a square with none.
    pub thunk_bytes: [u8; 5],
    pub delete: usize,
    pub delete_bytes: [u8; 76],
}

/// In what a square of the ground holds, its share of the file it was
/// loaded from, a shared count of Microsoft's C++ library or nothing. In
/// such a count, how many shares there are and how many hold on to the
/// count itself, a `u32` each.
pub const SQUARE_FILE: usize = 0xA0;
pub const COUNT_SHARES: usize = 0x08;
pub const COUNT_ITSELF: usize = 0x0C;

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
    drop: CallSpot {
        run: 0xCA_1D18,
        bytes: &[
            0x48, 0x8B, 0xD8, // mov rbx,rax
            0x48, 0x8D, 0x48, 0x28, // lea rcx,[rax+28h]
            0xE8, 0xC7, 0x00, 0x3D, 0xFF, // call
            0xBA, 0xD0, 0x00, 0x00, 0x00, // mov edx,0D0h, the size of what is freed next
        ],
        call_at: 7,
        thunk: 0x7_1DEB,
    },
    thunk_bytes: [0xE9, 0xC0, 0x11, 0xC1, 0x00],
    delete: 0xC8_2FB0,
    delete_bytes: [
        0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
        0x48, 0x89, 0x74, 0x24, 0x10, // mov [rsp+10h],rsi
        0x57, // push rdi
        0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
        0x48, 0x8B, 0xB9, 0xA0, 0x00, 0x00, 0x00, // mov rdi,[rcx+0A0h]
        0x48, 0x8B, 0xF1, // mov rsi,rcx
        0xBB, 0xFF, 0xFF, 0xFF, 0xFF, // mov ebx,-1
        0x48, 0x85, 0xFF, // test rdi,rdi
        0x74, 0x29, // je
        0x8B, 0xC3, // mov eax,ebx
        0xF0, 0x0F, 0xC1, 0x47, 0x08, // lock xadd [rdi+8],eax
        0x83, 0xF8, 0x01, // cmp eax,1
        0x75, 0x1D, // jne
        0x48, 0x8B, 0x07, // mov rax,[rdi]
        0x48, 0x8B, 0xCF, // mov rcx,rdi
        0xFF, 0x10, // call [rax]
        0x8B, 0xC3, // mov eax,ebx
        0xF0, 0x0F, 0xC1, 0x47, 0x0C, // lock xadd [rdi+0Ch],eax
        0x83, 0xF8, 0x01, // cmp eax,1
        0x75, 0x09, // jne
        0x48, 0x8B, 0x07, // mov rax,[rdi]
        0x48, 0x8B, 0xCF, // mov rcx,rdi
        0xFF, 0x50, 0x08, // call [rax+8]
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};

    use super::*;

    #[test]
    fn the_bytes_of_the_old_ground_s_deleting_name_its_file_and_the_count() {
        for old in Version::ALL.into_iter().filter_map(Places::of) {
            // the call goes to the thunk and the thunk to the deleting
            assert_eq!(old.drop.goes_to(), Some(old.drop.thunk));
            let to = jump_target(old.drop.thunk, &old.thunk_bytes);
            assert_eq!(to, Some(old.delete));
            assert_eq!(displacement(&old.delete_bytes, 18), Some(SQUARE_FILE));
            assert_eq!(usize::from(old.delete_bytes[41]), COUNT_SHARES);
            assert_eq!(usize::from(old.delete_bytes[61]), COUNT_ITSELF);
            // a square with no file goes on right behind these bytes, as one whose file others hold does
            let end = old.delete_bytes.len();
            for (jump, over) in [(33, 0x74), (45, 0x75), (65, 0x75)] {
                assert_eq!(old.delete_bytes[jump], over);
                assert_eq!(jump + 2 + usize::from(old.delete_bytes[jump + 1]), end);
            }
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
