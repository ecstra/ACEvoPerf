//! Where the game sets its traffic on the ground. Once a frame it goes over
//! its traffic. It sets each car within 50 m of the camera on what a ray found
//! below it, and asks for a new ray, which the physics' thread answers. The
//! answers are kept by a car's number and stay as the car leaves the 50 m.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The two calls that go over the traffic, of a server's and of the
    /// game's own, with the world into `rcx`, what goes on in it into `rdx`
    /// and the time that went by into `xmm2`.
    pub passes: [CallSpot; 2],
    /// A car farther off goes without, `test cl,cl`, `je`.
    pub near: usize,
    pub near_bytes: [u8; 8],
    /// The look up of a near car's answer, under the lock over them. The
    /// call makes the place in the list out of the car's number at `rcx`.
    pub look: CallSpot,
    /// The jump that stands at that call's thunk, and where it goes.
    pub number_thunk_bytes: [u8; 5],
    pub number: usize,
    pub number_bytes: [u8; 18],
    /// Where no answer has the number, the car stays on its own way.
    pub none: usize,
    pub none_bytes: [u8; 14],
    /// No ray is asked for beyond the 50 m, `cmp byte ptr [rsp+30h],0`, `je`.
    pub ask: usize,
    pub ask_bytes: [u8; 11],
    /// An answer is there, under the same lock. The call finds or makes its
    /// place in the list at `rcx`, with the car's number at `r8`.
    pub answer: CallSpot,
}

/// In the world the traffic drives in, the answers about the ground below
/// its cars, found by a car's number, a `u64`.
pub const TRAFFIC_ANSWERS: usize = 0x1FA0;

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
    passes: [
        CallSpot {
            run: 0x9E_6E2B,
            bytes: &[
                0xC5, 0xF8, 0x28, 0xD6, // vmovaps xmm2,xmm6
                0x48, 0x8B, 0xD5, // mov rdx,rbp
                0x48, 0x8B, 0xCF, // mov rcx,rdi
                0xE8, 0x20, 0x24, 0x76, 0xFF, // call
            ],
            call_at: 10,
            thunk: 0x14_925A,
        },
        CallSpot {
            run: 0x9E_74CC,
            bytes: &[
                0xC5, 0xF8, 0x28, 0xD6, // vmovaps xmm2,xmm6
                0x48, 0x8B, 0xD6, // mov rdx,rsi
                0x48, 0x8B, 0xCB, // mov rcx,rbx
                0xE8, 0x7F, 0x1D, 0x76, 0xFF, // call
            ],
            call_at: 10,
            thunk: 0x14_925A,
        },
    ],
    near: 0x9B_AF4C,
    near_bytes: [0x84, 0xC9, 0x0F, 0x84, 0x60, 0x09, 0x00, 0x00],
    look: CallSpot {
        run: 0x9B_AF89,
        bytes: &[
            0x48, 0x8D, 0x4F, 0x20, // lea rcx,[rdi+20h]
            0xE8, 0xA4, 0xCC, 0x80, 0xFF, // call
            0x49, 0x23, 0x85, 0xD0, 0x1F, 0x00, 0x00, // and rax,[r13+1FD0h]
            0x48, 0x03, 0xC0, // add rax,rax
        ],
        call_at: 4,
        thunk: 0x1C_7C36,
    },
    number_thunk_bytes: [0xE9, 0x15, 0xD2, 0x6C, 0x00],
    number: 0x89_4E50,
    number_bytes: [
        0x48, 0x8B, 0xD1, // mov rdx,rcx
        0x48, 0xB9, 0x25, 0x23, 0x22, 0x84, 0xE4, 0x9C, 0xF2, 0xCB, // mov rcx,..
        0xE9, 0xA1, 0xB0, 0x84, 0xFF, // jmp
    ],
    none: 0x9B_AFD3,
    none_bytes: [
        0x33, 0xC9, // xor ecx,ecx
        0x48, 0x85, 0xC9, // test rcx,rcx
        0x49, 0x0F, 0x44, 0xC8, // cmove rcx,r8
        0x49, 0x3B, 0xC8, // cmp rcx,r8
        0x74, 0x20, // je
    ],
    ask: 0x9B_BB34,
    ask_bytes: [
        0x80, 0x7C, 0x24, 0x30, 0x00, 0x0F, 0x84, 0x9A, 0x00, 0x00, 0x00,
    ],
    answer: CallSpot {
        run: 0x98_91ED,
        bytes: &[
            0x4C, 0x8D, 0x47, 0x10, // lea r8,[rdi+10h]
            0x48, 0x8B, 0x0F, // mov rcx,[rdi]
            0x48, 0x81, 0xC1, 0xA0, 0x1F, 0x00, 0x00, // add rcx,1FA0h
            0x48, 0x8D, 0x54, 0x24, 0x30, // lea rdx,[rsp+30h]
            0xE8, 0xA3, 0x99, 0x76, 0xFF, // call
        ],
        call_at: 19,
        thunk: 0xF_2BA8,
    },
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};

    use super::*;

    #[test]
    fn the_bytes_of_the_traffic_s_ground_name_one_list_of_answers() {
        for ground in Version::ALL.into_iter().filter_map(Places::of) {
            let [remote, own] = &ground.passes;
            for spot in [remote, own, &ground.look, &ground.answer] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            assert_eq!(remote.thunk, own.thunk);
            let number = jump_target(ground.look.thunk, &ground.number_thunk_bytes);
            assert_eq!(number, Some(ground.number));
            // the look up takes the list's mask, and the answer the list itself
            let list = displacement(ground.answer.bytes, 10);
            assert_eq!(list, Some(TRAFFIC_ANSWERS));
            let mask = displacement(ground.look.bytes, 12);
            assert_eq!(mask, Some(TRAFFIC_ANSWERS + 0x30));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
