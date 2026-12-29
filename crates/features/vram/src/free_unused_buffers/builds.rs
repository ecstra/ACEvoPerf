//! The versions of the game whose files were checked to be stored plain. One
//! that compresses them would load slower without the GPU's decompression, so
//! each new version is checked before it comes in here.

use base::game_build::Version;

/// Whether this version stores its files plain.
// #[gamma::skip(reason = "both versions there are do, so the answer is the same for each until a new one comes")]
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
}
