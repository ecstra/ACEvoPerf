//! Where the game lays out the pieces of the free roam ground, four at a
//! time.

use base::game_build::Version;
use engine::patch::{CallSpot, Thunk};

/// An instruction with a number in it, which is one of its bytes.
pub struct Number {
    pub at: usize,
    pub bytes: &'static [u8],
    /// Which byte the number is.
    pub number: usize,
}

/// A job lays the ground out once a frame. It hands out the pieces that are
/// missing, the nearest first, as long as fewer than four are at work. Each
/// has a place to work in, and the ground has lists of the places, made with
/// it. A piece comes in two kinds, one of which may only take three.
pub struct Places {
    /// As the ground is made, the length of three of the lists into `edi`,
    /// the place itself, those that are taken and the pieces at work, with
    /// what makes them.
    pub made: Number,
    pub lists_bytes: [u8; 52],
    /// Further on, the length of the other two into `esi`, the places that
    /// have their memory and when each was last used.
    pub other_lists: Number,
    /// The three walks over the places, each up to the last.
    pub walks: [Number; 3],
    /// How many pieces are at work, asked before the first is handed out and
    /// before each, with the list of them into `rcx`. Behind the call the
    /// answer is held against the most.
    pub asked: [CallSpot; 2],
    /// The function that counts them.
    pub count: Thunk,
    /// How many of the second kind are at work, in `r13d`, against the most,
    /// and the jump out where there are as many.
    pub second_kind: Number,
}

impl Places {
    /// The bytes of the comparing of the second kind, and of the jump.
    pub const COMPARE: usize = 4;
    pub const JUMP: usize = 6;

    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }
}

static V0_10_2: Places = Places {
    made: Number {
        at: 0xC7_E478,
        bytes: &[0xBF, 0x04, 0x00, 0x00, 0x00], // mov edi,4
        number: 1,
    },
    lists_bytes: [
        0x8B, 0xD7, // mov edx,edi
        0x49, 0x8D, 0x8D, 0xA0, 0x05, 0x00, 0x00, // lea rcx,[r13+5A0h]
        0xE8, 0xFA, 0xFE, 0x39, 0xFF, // call
        0xC6, 0x44, 0x24, 0x40, 0x00, // mov byte ptr [rsp+40h],0
        0x4C, 0x8D, 0x44, 0x24, 0x40, // lea r8,[rsp+40h]
        0x8B, 0xD7, // mov edx,edi
        0x49, 0x8D, 0x8D, 0xB8, 0x05, 0x00, 0x00, // lea rcx,[r13+5B8h]
        0xE8, 0x3B, 0xB6, 0x42, 0xFF, // call
        0x8B, 0xD7, // mov edx,edi
        0x49, 0x8D, 0x8D, 0x20, 0x06, 0x00, 0x00, // lea rcx,[r13+620h]
        0xE8, 0x6C, 0x69, 0x4B, 0xFF, // call
    ],
    other_lists: Number {
        at: 0xC8_03D2,
        bytes: &[
            0x49, 0x8D, 0x8D, 0xD8, 0x05, 0x00, 0x00, // lea rcx,[r13+5D8h]
            0x4C, 0x8D, 0x44, 0x24, 0x40, // lea r8,[rsp+40h]
            0xBE, 0x04, 0x00, 0x00, 0x00, // mov esi,4
            0x8B, 0xD6, // mov edx,esi
            0xE8, 0xF4, 0x96, 0x42, 0xFF, // call
            0x49, 0x8D, 0x9D, 0xF8, 0x05, 0x00, 0x00, // lea rbx,[r13+5F8h]
        ],
        number: 13,
    },
    walks: [
        Number {
            at: 0xCA_0B6C,
            bytes: &[
                0xFF, 0xC3, // inc ebx
                0x48, 0x83, 0xC6, 0x04, // add rsi,4
                0x83, 0xFB, 0x04, // cmp ebx,4
                0x7C, 0x99, // jl
            ],
            number: 8,
        },
        Number {
            at: 0xCA_1037,
            bytes: &[
                0xFF, 0xC6, // inc esi
                0x83, 0xFE, 0x04, // cmp esi,4
                0x7C, 0xD6, // jl
            ],
            number: 4,
        },
        Number {
            at: 0xCA_1297,
            bytes: &[
                0xFF, 0xC7, // inc edi
                0x83, 0xFF, 0x04, // cmp edi,4
                0x0F, 0x8D, 0x61, 0xFD, 0xFF, 0xFF, // jge
            ],
            number: 4,
        },
    ],
    asked: [
        CallSpot {
            run: 0xCA_0E13,
            bytes: &[
                0x49, 0x8D, 0x8C, 0x24, 0x20, 0x06, 0x00, 0x00, // lea rcx,[r12+620h]
                0xE8, 0x91, 0x16, 0x52, 0xFF, // call
                0x83, 0xF8, 0x04, // cmp eax,4
                0x0F, 0x8D, 0xEA, 0x04, 0x00, 0x00, // jge
            ],
            call_at: 8,
            thunk: 0x1C_24B1,
        },
        CallSpot {
            run: 0xCA_0EE2,
            bytes: &[
                0x48, 0x8B, 0xCF, // mov rcx,rdi
                0xE8, 0xC7, 0x15, 0x52, 0xFF, // call
                0x83, 0xF8, 0x04, // cmp eax,4
                0x0F, 0x8D, 0x1D, 0x04, 0x00, 0x00, // jge
                0x41, 0x80, 0x3E, 0x00, // cmp byte ptr [r14],0
                0x74, 0x13, // je
                0x40, 0x84, 0xF6, // test sil,sil
                0x0F, 0x85, 0x0E, 0x04, 0x00, 0x00, // jne
            ],
            call_at: 3,
            thunk: 0x1C_24B1,
        },
    ],
    count: Thunk {
        at: 0x1C_24B1,
        jump: [0xE9, 0x4A, 0xB0, 0xAD, 0x00],
        function: 0xC9_D500,
        bytes: &[
            0x48, 0x8B, 0x51, 0x08, // mov rdx,[rcx+8]
            0x48, 0xB8, 0x67, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, // mov rax,..
            0x48, 0x2B, 0x11, // sub rdx,[rcx]
            0x48, 0xF7, 0xEA, // imul rdx
            0x48, 0xC1, 0xFA, 0x03, // sar rdx,3
            0x48, 0x8B, 0xC2, // mov rax,rdx
            0x48, 0xC1, 0xE8, 0x3F, // shr rax,3Fh
            0x48, 0x03, 0xC2, // add rax,rdx
            0xC3, // ret
        ],
    },
    second_kind: Number {
        at: 0xCA_0F02,
        bytes: &[
            0x41, 0x83, 0xFD, 0x03, // cmp r13d,3
            0x0F, 0x8D, 0x04, 0x04, 0x00, 0x00, // jge
        ],
        number: 3,
    },
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;

    use super::*;

    fn places() -> impl Iterator<Item = &'static Places> {
        Version::ALL.into_iter().filter_map(Places::of)
    }

    /// Where the jump whose last four bytes end at `end` in the run at `at`
    /// goes.
    fn goes_to(at: usize, bytes: &[u8], end: usize) -> usize {
        let offset = i32::from_le_bytes(bytes[end - 4..end].try_into().unwrap());
        (at + end)
            .checked_add_signed(isize::try_from(offset).unwrap())
            .unwrap()
    }

    #[test]
    fn every_length_and_every_walk_is_four_and_the_second_kind_has_three() {
        for places in places() {
            for number in [&places.made, &places.other_lists]
                .into_iter()
                .chain(&places.walks)
            {
                assert_eq!(number.bytes[number.number], 4, "{:X}", number.at);
            }
            let second = &places.second_kind;
            assert_eq!(second.bytes[second.number], 3);
            for asked in &places.asked {
                let compare = asked.call_at + 5;
                assert_eq!(asked.bytes[compare..compare + 3], [0x83, 0xF8, 4]);
            }
        }
    }

    #[test]
    fn all_five_lists_are_made_with_one_of_the_two_lengths() {
        for places in places() {
            let first = [5, 29, 43].map(|at| displacement(&places.lists_bytes, at));
            assert_eq!(first, [Some(0x5A0), Some(0x5B8), Some(0x620)]);
            let bytes = places.other_lists.bytes;
            let others = [3, 27].map(|at| displacement(bytes, at));
            assert_eq!(others, [Some(0x5D8), Some(0x5F8)]);
        }
    }

    #[test]
    fn both_calls_count_the_same_list_and_nothing_else_is_asked() {
        for places in places() {
            for asked in &places.asked {
                assert_eq!(asked.goes_to(), Some(places.count.at));
                assert_eq!(asked.thunk, places.count.at);
            }
            let thunk = &places.count;
            assert_eq!(thunk.goes_to(), Some(thunk.function));
        }
    }

    #[test]
    fn too_many_of_the_second_kind_and_too_many_of_all_leave_by_the_same_way() {
        for places in places() {
            let [_, each] = &places.asked;
            let second = &places.second_kind;
            assert_eq!(second.bytes.len(), Places::COMPARE + Places::JUMP);
            // the comparing of the second kind comes right behind the bytes of the call
            assert_eq!(each.run + each.bytes.len(), second.at);
            let out = goes_to(second.at, second.bytes, second.bytes.len());
            assert_eq!(goes_to(each.run, each.bytes, each.call_at + 14), out);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
