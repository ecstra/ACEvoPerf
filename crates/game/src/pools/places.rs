//! Where the game sizes its texture pool and the budget of its meshes.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The renderer handing itself (`rcx`) and the mesh streamer's budget
    /// block (`r8`) to the pool sizing, `lea r8,[r15+13B8h]`,
    /// `lea rdx,[r15+1190h]`, `mov rcx,[r15+8]`, `call`.
    pub sizing: CallSpot,
    /// The game's `tile_pool_mb` setting, an `i32` the game reads when it
    /// makes the tile pool, 0 for its own sizing.
    pub tile_pool_mb_setting: usize,
}

impl Places {
    /// The places in this version.
    pub fn of(version: Version) -> &'static Places {
        match version {
            Version::V0_10_1 => &V0_10_1,
            Version::V0_10_2 => &V0_10_2,
        }
    }
}

/// The sizing itself lies at `0x1ED5E50`.
static V0_10_1: Places = Places {
    sizing: CallSpot {
        run: 0x1F5_8E68,
        bytes: &[
            0x4D, 0x8D, 0x87, 0xB8, 0x13, 0x00, 0x00, 0x49, 0x8D, 0x97, 0x90, 0x11, 0x00, 0x00,
            0x49, 0x8B, 0x4F, 0x08, 0xE8, 0x77, 0x86, 0x14, 0xFE,
        ],
        call_at: 18,
        thunk: 0xA_14F6,
    },
    tile_pool_mb_setting: 0x720_3520,
};

/// The sizing itself lies at `0x1EF3710`.
static V0_10_2: Places = Places {
    sizing: CallSpot {
        run: 0x1F7_65F8,
        bytes: &[
            0x4D, 0x8D, 0x87, 0xB8, 0x13, 0x00, 0x00, 0x49, 0x8D, 0x97, 0x90, 0x11, 0x00, 0x00,
            0x49, 0x8B, 0x4F, 0x08, 0xE8, 0x76, 0xB6, 0x12, 0xFE,
        ],
        call_at: 18,
        thunk: 0xA_1C85,
    },
    tile_pool_mb_setting: 0x722_A760,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_version_s_call_lands_on_its_own_thunk() {
        for version in Version::ALL {
            let sizing = &Places::of(version).sizing;
            assert_eq!(sizing.goes_to(), Some(sizing.thunk), "{version:?}");
        }
    }
}
