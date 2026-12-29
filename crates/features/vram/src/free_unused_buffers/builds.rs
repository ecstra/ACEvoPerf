//! The game builds whose files were checked to be stored plain. A build
//! that compresses them would load slower without the GPU's decompression,
//! so each new one is checked before it comes in here.

use base::game_build::Version;

/// Whether this version is known to store its files plain.
pub fn stores_plain(version: Version) -> bool {
    match version {
        Version::V0_10_1 | Version::V0_10_2 => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_checked_builds_store_their_files_plain() {
        assert!(Version::of(0x6B1B_DFE2).is_some_and(stores_plain));
        assert!(Version::of(0x6B22_C5E3).is_some_and(stores_plain));
    }

    #[test]
    fn a_build_nobody_checked_is_left_alone() {
        assert!(!Version::of(0x6A9E_C72A).is_some_and(stores_plain));
        assert!(!Version::of(0).is_some_and(stores_plain));
    }
}
