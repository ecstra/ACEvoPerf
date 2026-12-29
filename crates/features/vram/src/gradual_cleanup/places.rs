//! What the game lets go of stands in one of three lists. As a frame starts,
//! the list of three frames ago is emptied, all of it at once.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The two calls that empty a list, with the streaming object into `rcx`
    /// and the list into `rdx`, one as a frame starts and one that goes over
    /// all three lists before a graphics change.
    pub frame: CallSpot,
    pub all: CallSpot,
    /// In the emptying, the giving back of one texture or buffer, which goes
    /// into `rcx`, and right behind it the freeing of the game's own note of
    /// it, with its size into `edx`.
    pub give_back: CallSpot,
    pub free: CallSpot,
    /// The jump that stands at the first one's thunk, to the function
    /// `buffer_freeing` tells of.
    pub give_back_thunk_bytes: [u8; 5],
}

/// In the game's note of a texture or a buffer, how many bytes of the card's
/// it takes, a `u64`.
pub const CARD_MEMORY_SIZE: usize = 0x28;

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
    frame: CallSpot {
        run: 0x1EA_1290,
        bytes: &[
            0x49, 0x8B, 0xD6, // mov rdx,r14
            0x48, 0x8B, 0xCF, // mov rcx,rdi
            0xE8, 0xC0, 0xB3, 0x2C, 0xFE, // call
        ],
        call_at: 6,
        thunk: 0x16_C65B,
    },
    all: CallSpot {
        run: 0x1EA_403F,
        bytes: &[
            0x48, 0x8B, 0xCB, // mov rcx,rbx
            0x48, 0x81, 0xC2, 0x68, 0xD4, 0x00, 0x00, // add rdx,0D468h
            0x48, 0x03, 0xD3, // add rdx,rbx
            0xE8, 0x0A, 0x86, 0x2C, 0xFE, // call
        ],
        call_at: 13,
        thunk: 0x16_C65B,
    },
    give_back: CallSpot {
        run: 0x1EA_3D80,
        bytes: &[
            0x48, 0x8B, 0x33, // mov rsi,[rbx]
            0x4C, 0x89, 0x23, // mov [rbx],r12
            0x48, 0x85, 0xF6, // test rsi,rsi
            0x74, 0x15, // je
            0x48, 0x8B, 0xCE, // mov rcx,rsi
            0xE8, 0x52, 0x22, 0x1D, 0xFE, // call
        ],
        call_at: 14,
        thunk: 0x7_5FE5,
    },
    free: CallSpot {
        run: 0x1EA_3D93,
        bytes: &[
            0xBA, 0x38, 0x00, 0x00, 0x00, // mov edx,38h
            0x48, 0x8B, 0xCE, // mov rcx,rsi
            0xE8, 0xC1, 0x0B, 0x2B, 0xFE, // call
        ],
        call_at: 8,
        thunk: 0x15_4961,
    },
    give_back_thunk_bytes: [0xE9, 0x16, 0x70, 0xFF, 0x01],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::jump_target;

    use super::*;
    use crate::shared::buffer_freeing;

    #[test]
    fn the_bytes_of_the_old_memory_s_giving_back_belong_together() {
        for version in Version::ALL {
            let Some(old) = Places::of(version) else {
                continue;
            };
            // whoever changes the way to the freeing knows the freeing too
            let freeing = buffer_freeing::places::Places::of(version).unwrap();
            assert_eq!(usize::from(freeing.size_bytes[3]), CARD_MEMORY_SIZE);
            for spot in [&old.frame, &old.all, &old.give_back, &old.free] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            assert_eq!(old.frame.thunk, old.all.thunk);
            // the freeing comes right behind the giving back, of the same note
            assert_eq!(old.free.run, old.give_back.run + old.give_back.bytes.len());
            let given = jump_target(old.give_back.thunk, &old.give_back_thunk_bytes);
            assert_eq!(given, Some(freeing.function));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
