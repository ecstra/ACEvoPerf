//! Where the game does the sums, each a function of its own that hundreds of
//! places in the exe call.

use base::game_build::Version;
use engine::patch::Thunk;

pub struct Places {
    /// Two matrices multiplied, with room for the product into `rcx` and the
    /// two into `rdx` and `r8`. It answers the room.
    pub multiply: Thunk,
    /// The matrix that changes nothing, into the room at `rcx`, which it
    /// answers.
    pub unchanged: Thunk,
    /// The middle and the reach of the box at `rcx`, from its corners.
    pub measure: Thunk,
    /// An empty box, into the room at `rcx`, which it answers.
    pub empty_box: Thunk,
}

/// The words of 8 bytes in a box. The first says what kind of box it is, then
/// come its two corners and its middle, three `f32` each, and its reach.
pub const BOX_WORDS: usize = 6;

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }

    pub fn all(&self) -> [&Thunk; 4] {
        [
            &self.multiply,
            &self.unchanged,
            &self.measure,
            &self.empty_box,
        ]
    }
}

static V0_10_2: Places = Places {
    multiply: Thunk {
        at: 0x18_35E5,
        jump: [0xE9, 0x26, 0x40, 0x57, 0x00],
        function: 0x6F_7610,
        bytes: &[
            0x48, 0x8B, 0xC4, // mov rax,rsp
            0x55, // push rbp
            0x53, // push rbx
            0x48, 0x8D, 0x68, 0x88, // lea rbp,[rax-78h]
            0x48, 0x81, 0xEC, 0x68, 0x01, 0x00, 0x00, // sub rsp,168h
            0xC5, 0xFA, 0x10, 0x02, // vmovss xmm0,[rdx]
        ],
    },
    unchanged: Thunk {
        at: 0x17_E1C1,
        jump: [0xE9, 0xFA, 0xEF, 0x57, 0x00],
        function: 0x6F_D1C0,
        bytes: &[
            0x40, 0x53, // push rbx
            0x48, 0x83, 0xEC, 0x30, // sub rsp,30h
            0x45, 0x33, 0xC9, // xor r9d,r9d
            0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00, 0x00, // mov dword ptr [rsp+20h],0
            0x45, 0x33, 0xC0, // xor r8d,r8d
            0xBA, 0x01, 0x00, 0x00, 0x00, // mov edx,1
            0x48, 0x8B, 0xD9, // mov rbx,rcx
        ],
    },
    measure: Thunk {
        at: 0x5_871F,
        jump: [0xE9, 0x1C, 0x80, 0xB1, 0x02],
        function: 0x2B7_0740,
        bytes: &[
            0x40, 0x53, // push rbx
            0x48, 0x83, 0xEC, 0x70, // sub rsp,70h
            0xC5, 0xF8, 0x29, 0x74, 0x24, 0x60, // vmovaps [rsp+60h],xmm6
            0xC5, 0xF8, 0x29, 0x7C, 0x24, 0x50, // vmovaps [rsp+50h],xmm7
            0x48, 0x8D, 0x54, 0x24, 0x20, // lea rdx,[rsp+20h]
        ],
    },
    empty_box: Thunk {
        at: 0x6_B51D,
        jump: [0xE9, 0xFE, 0x38, 0xB0, 0x02],
        function: 0x2B6_EE20,
        bytes: &[
            0x40, 0x53, // push rbx
            0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
            0x48, 0x8D, 0x05, 0x53, 0x84, 0x95, 0x00, // lea rax,[the box's kind]
            0x48, 0x8B, 0xD9, // mov rbx,rcx
            0x48, 0x89, 0x01, // mov [rcx],rax
            0x33, 0xC0, // xor eax,eax
            0x48, 0x89, 0x41, 0x08, // mov [rcx+8],rax
            0x48, 0x89, 0x41, 0x10, // mov [rcx+10h],rax
            0x48, 0x89, 0x41, 0x18, // mov [rcx+18h],rax
            0x48, 0x89, 0x41, 0x20, // mov [rcx+20h],rax
            0x48, 0x89, 0x41, 0x28, // mov [rcx+28h],rax
        ],
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_thunk_goes_to_its_function() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            for thunk in places.all() {
                assert_eq!(thunk.goes_to(), Some(thunk.function));
            }
        }
    }

    #[test]
    fn a_box_ends_where_the_game_s_does() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            // the last word the game empties
            let last = places.empty_box.bytes.last().copied().map(usize::from);
            assert_eq!(last, Some((BOX_WORDS - 1) * 8));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
