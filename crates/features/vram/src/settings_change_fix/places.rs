//! How the game makes its renderer, at startup and again on every graphics
//! change. It empties the queue of memory to free, destroys the old
//! renderer where there is one, and builds the new one, which sizes the
//! texture pool and the mesh budget last.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// Building the renderer in the memory at `rcx`, from the object at
    /// `rdx` that `layout::RENDERER_STREAMING` starts from and the settings
    /// at `r8`.
    pub build: CallSpot,
    /// The two reads of the remainder for the streaming object (`rcx`), the
    /// mesh budget's and the texture pool's. Each answers in MB, -1 where
    /// the budget could not be asked for.
    pub remainder: [CallSpot; 2],
    /// The megabytes the remainder leaves out for the world, an `i32`.
    pub world_reserve_mb: usize,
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
    // mov r8,rax; mov rdx,r14; mov rcx,rbx; call
    build: CallSpot {
        run: 0x8F_C37F,
        bytes: &[
            0x4C, 0x8B, 0xC0, 0x49, 0x8B, 0xD6, 0x48, 0x8B, 0xCB, 0xE8, 0xD0, 0x93, 0x8A, 0xFF,
        ],
        call_at: 9,
        thunk: 0x1A_575D,
    },
    remainder: [
        // call; mov [rbp+77h],rax; test rax,rax
        CallSpot {
            run: 0x1EA_1C2B,
            bytes: &[
                0xE8, 0xE6, 0xF1, 0x1F, 0xFE, 0x48, 0x89, 0x45, 0x77, 0x48, 0x85, 0xC0,
            ],
            call_at: 0,
            thunk: 0xA_0E16,
        },
        // call; mov [rbp-29h],rax; mov rdx,rax; test rax,rax
        CallSpot {
            run: 0x1EA_1E2B,
            bytes: &[
                0xE8, 0xE6, 0xEF, 0x1F, 0xFE, 0x48, 0x89, 0x45, 0xD7, 0x48, 0x8B, 0xD0, 0x48, 0x85,
                0xC0,
            ],
            call_at: 0,
            thunk: 0xA_0E16,
        },
    ],
    world_reserve_mb: 0x675_1F18,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_call_of_the_renderer_s_remaking_goes_to_its_thunk() {
        for remake in Version::ALL.into_iter().filter_map(Places::of) {
            let [meshes, textures] = &remake.remainder;
            for spot in [&remake.build, meshes, textures] {
                assert_eq!(spot.goes_to(), Some(spot.thunk), "at {:#X}", spot.run);
            }
            assert_eq!(meshes.thunk, textures.thunk);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
