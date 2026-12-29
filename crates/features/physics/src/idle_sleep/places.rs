//! Where the physics waits. It has a thread of its own that goes round in a
//! loop. It reads the clock and goes round again while its next step is not
//! due.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The top of the loop, with the controller in `rsi`, `vzeroupper`,
    /// `call`, `vmovaps xmm7,xmm0`, `xor ebp,ebp`,
    /// `vcomisd xmm0,[rsi+190h]`, `jbe` past the step.
    pub ask: CallSpot,
    /// The jump that stands at the clock's thunk, and the clock.
    pub clock_thunk_bytes: [u8; 5],
    pub clock: usize,
    pub clock_bytes: [u8; 22],
    /// The end of the loop, which goes on until the controller says that it
    /// is over, `cmp byte ptr [rsi+2E36h],0`, `je`.
    pub over: usize,
    pub over_bytes: [u8; 13],
}

/// In the physics' controller, whether the physics is over, a `u8`, after
/// which its thread ends.
pub const PHYSICS_OVER: usize = 0x2E36;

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
    ask: CallSpot {
        run: 0x158_F5A0,
        bytes: &[
            0xC5, 0xF8, 0x77, // vzeroupper
            0xE8, 0x6E, 0xC7, 0xC0, 0xFE, // call
            0xC5, 0xF8, 0x28, 0xF8, // vmovaps xmm7,xmm0
            0x33, 0xED, // xor ebp,ebp
            0xC5, 0xF9, 0x2F, 0x86, 0x90, 0x01, 0x00, 0x00, // vcomisd xmm0,[rsi+190h]
            0x0F, 0x86, 0x70, 0x03, 0x00, 0x00, // jbe
        ],
        call_at: 3,
        thunk: 0x19_BD16,
    },
    clock_thunk_bytes: [0xE9, 0xC5, 0x9E, 0x96, 0x02],
    clock: 0x2B0_5BE0,
    clock_bytes: [
        0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
        0x80, 0x3D, 0x9B, 0x44, 0xC7, 0x03, 0x00, // cmp byte ptr [..],0
        0x74, 0x09, // je
        0x48, 0x83, 0xC4, 0x28, // add rsp,28h
        0xE9, 0x21, 0x4C, 0x50, 0xFD, // jmp
    ],
    over: 0x158_F92C,
    over_bytes: [
        0x80, 0xBE, 0x36, 0x2E, 0x00, 0x00, 0x00, // cmp byte ptr [rsi+2E36h],0
        0x0F, 0x84, 0x67, 0xFC, 0xFF, 0xFF, // je
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::{displacement, jump_target};

    use super::*;
    use crate::shared::PHYSICS_STEP_END;

    #[test]
    fn the_bytes_of_the_physics_loop_name_what_it_waits_for() {
        for rest in Version::ALL.into_iter().filter_map(Places::of) {
            let ask = &rest.ask;
            assert_eq!(ask.goes_to(), Some(ask.thunk));
            let clock = jump_target(ask.thunk, &rest.clock_thunk_bytes);
            assert_eq!(clock, Some(rest.clock));
            assert_eq!(displacement(ask.bytes, 18), Some(PHYSICS_STEP_END));
            // past the step it goes to the end of the loop, and from there back to its top
            let end = ask.run + ask.bytes.len();
            assert_eq!(end + displacement(ask.bytes, 24).unwrap(), rest.over);
            assert_eq!(displacement(&rest.over_bytes, 2), Some(PHYSICS_OVER));
            let behind = rest.over + rest.over_bytes.len();
            let back = displacement(&rest.over_bytes, 9).unwrap();
            assert_eq!(behind + back - (1 << 32), ask.run);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
