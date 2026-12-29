//! Where the game gives back the threads it borrows while a world loads.

use base::game_build::Version;
use engine::patch::{CallSpot, Thunk};

/// For a load the game takes threads from the drawing and the physics, so 3
/// for loading become 12 on a processor with 16. One function gives them
/// back, and it does nothing where they are back already.
pub struct Places {
    /// Its first call, once the scene is there and the cars may not be, with
    /// the client into `rcx`.
    pub scene_ready: CallSpot,
    /// Its second, once the load is complete.
    pub complete: CallSpot,
    /// The function.
    pub give_back: Thunk,
    /// Where it looks whether the threads are out, and notes that they are
    /// back.
    pub out: (usize, &'static [u8]),
}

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
    scene_ready: CallSpot {
        run: 0x7D_71C7,
        bytes: &[
            0xC6, 0x81, 0x20, 0x14, 0x00, 0x00, 0x01, // mov byte ptr [rcx+1420h],1
            0xE8, 0xCE, 0x6E, 0x93, 0xFF, // call
        ],
        call_at: 7,
        thunk: 0x10_E0A1,
    },
    complete: CallSpot {
        run: 0x7C_522E,
        bytes: &[
            0x80, 0xBF, 0x20, 0x14, 0x00, 0x00, 0x00, // cmp byte ptr [rdi+1420h],0
            0x0F, 0x84, 0x30, 0x03, 0x00, 0x00, // je
            0x48, 0x8B, 0xCF, // mov rcx,rdi
            0xE8, 0x5E, 0x8E, 0x94, 0xFF, // call
        ],
        call_at: 16,
        thunk: 0x10_E0A1,
    },
    give_back: Thunk {
        at: 0x10_E0A1,
        jump: [0xE9, 0x8A, 0x16, 0x6D, 0x00],
        function: 0x7D_F730,
        bytes: &[
            0x48, 0x89, 0x5C, 0x24, 0x10, // mov [rsp+10h],rbx
            0x48, 0x89, 0x74, 0x24, 0x18, // mov [rsp+18h],rsi
            0x48, 0x89, 0x7C, 0x24, 0x20, // mov [rsp+20h],rdi
            0x55, // push rbp
            0x41, 0x56, // push r14
            0x41, 0x57, // push r15
            0x48, 0x8D, 0x6C, 0x24, 0xF0, // lea rbp,[rsp-10h]
            0x48, 0x81, 0xEC, 0x10, 0x01, 0x00, 0x00, // sub rsp,110h
        ],
    },
    out: (
        0x7D_F769,
        &[
            0x44, 0x38, 0xB9, 0x11, 0x15, 0x00, 0x00, // cmp [rcx+1511h],r15b
            0x0F, 0x84, 0xA4, 0x03, 0x00, 0x00, // je
            0x44, 0x88, 0xB9, 0x11, 0x15, 0x00, 0x00, // mov [rcx+1511h],r15b
        ],
    ),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_calls_give_the_threads_back_by_the_same_function() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            for spot in [&places.scene_ready, &places.complete] {
                // all from the call to the end of its run goes, so nothing may follow it
                assert_eq!(spot.call_at + 5, spot.bytes.len(), "at {:#X}", spot.run);
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
                assert_eq!(spot.thunk, places.give_back.at);
            }
            assert_eq!(places.give_back.goes_to(), Some(places.give_back.function));
        }
    }

    #[test]
    fn the_second_call_waits_for_what_the_first_notes() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            // both name the client's note that the scene is there
            assert_eq!(places.scene_ready.bytes[2..6], places.complete.bytes[2..6]);
            // the function looks at the same note it takes away
            let (at, out) = places.out;
            assert_eq!(out[3..7], out[16..20]);
            assert!((0..0x100).contains(&(at - places.give_back.function)));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
