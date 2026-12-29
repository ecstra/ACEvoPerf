//! Where the game hears from its menu's engine that a page has loaded.

use super::CallSpot;

/// A helper of the game's runs the engine. As a page has loaded it keeps the
/// page's address and then looks for the driving screen's name in it.
pub struct MenuPages {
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

/// Of the 0.10.2 exe.
pub(super) const BUILD_0_10_2: MenuPages = MenuPages {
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
    use super::*;
    use crate::game::BUILDS;

    #[test]
    fn the_call_goes_to_its_thunk_and_the_look_is_for_the_driving_screen() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.menu_pages.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for place in places {
            let spot = &place.keep;
            assert_eq!(spot.bytes[spot.call_at], 0xE8);
            assert_eq!(spot.call_at + 5, spot.bytes.len());
            let number =
                |bytes: &[u8], at| i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
            let next = i64::try_from(spot.run + spot.bytes.len()).unwrap();
            let to = next + i64::from(number(spot.bytes, spot.call_at + 1));
            assert_eq!(to, i64::try_from(spot.thunk).unwrap());
            // the game looks for the name in the address it just kept
            assert!(spot.run + spot.bytes.len() < place.look);
            let length = usize::try_from(number(&place.look_bytes, 2)).unwrap();
            assert_eq!(length, DRIVING_PAGE.len());
        }
    }
}
