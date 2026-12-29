//! Where the game hears from its menu's engine that a page has loaded.

use base::game_build::Version;
use engine::patch::CallSpot;

/// A helper of the game's runs the engine. As a page has loaded it keeps the
/// page's address and then looks for the driving screen's name in it.
pub struct Places {
    /// The keeping, with the string it goes into in `rcx`, the bytes of the
    /// address in `rdx` and how many in `r8`.
    pub keep: CallSpot,
    /// The looking, with nine bytes into `r9d`, the address into `rdx` and
    /// the name into `r8`.
    pub look: usize,
    pub look_bytes: [u8; 16],
}

/// What the game looks for in a page's address to tell the driving screen.
pub const DRIVING_PAGE: &[u8] = b"/hud.html";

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
    keep: CallSpot {
        run: 0xE5_C6B4,
        bytes: &[
            0x4C, 0x8B, 0xC0, // mov r8,rax
            0x48, 0x8B, 0xCE, // mov rcx,rsi
            0x48, 0x8B, 0xD3, // mov rdx,rbx
            0xE8, 0x33, 0xD5, 0x25, 0xFF, // call
        ],
        call_at: 9,
        thunk: 0xB_9BF5,
    },
    look: 0xE5_C6DA,
    look_bytes: [
        0x41, 0xB9, 0x09, 0x00, 0x00, 0x00, // mov r9d,9
        0x48, 0x8B, 0xD3, // mov rdx,rbx
        0x4C, 0x8D, 0x05, 0x86, 0x97, 0x69, 0x02, // lea r8,[..], "/hud.html"
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;

    use super::*;

    #[test]
    fn the_call_goes_to_its_thunk_and_the_look_is_for_the_driving_screen() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            let spot = &places.keep;
            assert_eq!(spot.goes_to(), Some(spot.thunk));
            assert_eq!(spot.call_at + 5, spot.bytes.len());
            // the game looks for the name in the address it just kept
            assert!(spot.run + spot.bytes.len() < places.look);
            let length = displacement(&places.look_bytes, 2);
            assert_eq!(length, Some(DRIVING_PAGE.len()));
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}
