//! The game builds whose files were checked to be stored plain. A build
//! that compresses them would load slower without the GPU's decompression,
//! so each new one is checked before it comes in here.

/// The exe stamps of 0.10.1+release.112 and 0.10.2+release.122.
const CHECKED: [u32; 2] = [0x6B1B_DFE2, 0x6B22_C5E3];

/// Whether the build with `stamp` is known to store its files plain.
pub fn stores_plain(stamp: u32) -> bool {
    CHECKED.contains(&stamp)
}

#[cfg(test)]
mod tests {
    use acevo_core::game_build::known_build;

    use super::*;

    #[test]
    fn the_two_checked_builds_store_their_files_plain() {
        assert!(stores_plain(0x6B1B_DFE2));
        assert!(stores_plain(0x6B22_C5E3));
    }

    #[test]
    fn a_build_nobody_checked_is_left_alone() {
        assert!(!stores_plain(0x6A9E_C72A));
        assert!(!stores_plain(0));
    }

    #[test]
    fn every_checked_build_is_one_the_mod_knows() {
        for stamp in CHECKED {
            assert!(known_build(stamp).is_some(), "{stamp:#X}");
        }
    }
}
