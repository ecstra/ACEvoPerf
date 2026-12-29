//! Where the game hands the culling shader of its main view over, each time it
//! builds its renderer.

use base::game_build::Version;
use engine::patch::CallSpot;

use crate::shared::shader_handover::ShaderHandover;

pub struct Places {
    pub handover: ShaderHandover,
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
    // `InstanceVisibilityInstanceCullWithHiZOcclusionCulling`, 24,760 bytes
    handover: ShaderHandover {
        // mov r8d,60B8h; lea rdx,[shader]; lea rcx,[rbp+48h]; call
        take: CallSpot {
            run: 0x213_60B8,
            bytes: &[
                0x41, 0xB8, 0xB8, 0x60, 0x00, 0x00, 0x48, 0x8D, 0x15, 0x8B, 0xFB, 0x5F, 0x01, 0x48,
                0x8D, 0x4D, 0x48, 0xE8, 0xDA, 0x67, 0x04, 0xFE,
            ],
            call_at: 17,
            thunk: 0x17_C8A8,
        },
        shader: 0x373_5C50,
        shader_start: [
            0x44, 0x58, 0x42, 0x43, 0x22, 0x18, 0x7B, 0xCB, 0x49, 0x8A, 0x94, 0xAC, 0xBA, 0x33,
            0xE8, 0x97, 0x00, 0x13, 0xF0, 0x72, 0x01, 0x00, 0x00, 0x00, 0xB8, 0x60, 0x00, 0x00,
        ],
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_culling_shader_s_place_and_length_are_the_ones_its_call_loads() {
        for Places { handover } in Version::ALL.into_iter().filter_map(Places::of) {
            let take = &handover.take;
            assert_eq!(take.goes_to(), Some(take.thunk));
            assert_eq!(take.bytes[2..6], handover.shader_start[24..28]);
            let displacement = i32::from_le_bytes(take.bytes[9..13].try_into().unwrap());
            let loaded = (take.run + 13).checked_add_signed(isize::try_from(displacement).unwrap());
            assert_eq!(loaded, Some(handover.shader));
            assert_eq!(handover.shader_start[..4], *b"DXBC");
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
