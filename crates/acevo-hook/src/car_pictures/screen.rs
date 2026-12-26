//! Which screen the game has its menu open, read from the text the game makes
//! of it for its own log.

use std::ptr;
use std::slice;

use acevo_sys::game::layout;

/// How the text of the driving screen starts, whatever page of it.
const DRIVE: &[u8] = br#"command: "goto" parameters: "hud.html""#;

/// Whether the text is that of the driving screen.
///
/// # Safety
/// `text` is a string of Microsoft's C++ library that nobody changes
/// meanwhile, or nothing.
pub(super) unsafe fn is_the_drive(text: usize) -> bool {
    if text == 0 {
        return false;
    }
    let length = ptr::with_exposed_provenance::<usize>(text.wrapping_add(layout::STRING_LENGTH));
    // SAFETY: the caller vouches for the string, which has its length there.
    if unsafe { length.read() } < DRIVE.len() {
        return false;
    }
    // SAFETY: a string this long starts with the pointer to its bytes.
    let bytes = unsafe { ptr::with_exposed_provenance::<usize>(text).read() };
    // SAFETY: as many bytes as were just counted stand there.
    let start =
        unsafe { slice::from_raw_parts(ptr::with_exposed_provenance::<u8>(bytes), DRIVE.len()) };
    start == DRIVE
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A string laid out as the library's, whose bytes stand in itself where
    /// there are fifteen or fewer.
    pub(in crate::car_pictures) fn string(text: &str) -> [usize; 4] {
        let short = text.len() <= 15;
        let mut words = [0, 0, text.len(), if short { 15 } else { text.len() }];
        if short {
            for (index, byte) in text.bytes().enumerate() {
                words[index / 8] |= usize::from(byte) << (8 * (index % 8));
            }
        } else {
            words[0] = text.as_ptr().expose_provenance();
        }
        words
    }

    fn drives(text: &str) -> bool {
        let words = string(text);
        // SAFETY: laid out as the library's, and both outlive the call.
        unsafe { is_the_drive(words.as_ptr().expose_provenance()) }
    }

    #[test]
    fn only_the_driving_screen_is_one() {
        // as the game's own log has them
        for (text, wanted) in [
            (
                r#"command: "goto" parameters: "hud.html" parameters: "main/main""#,
                true,
            ),
            (r#"command: "goto" parameters: "hud.html""#, true),
            (r#"command: "GotoGarage""#, false),
            (r#"command: "goto_loadingpage" parameters: "none""#, false),
            (
                r#"command: "goto" parameters: "replay.html" parameters: "main/main" parameters: "hud.html" parameters: "main/main""#,
                false,
            ),
            (
                r#"command: "goto" parameters: "ingame.html" parameters: "pitlane/main""#,
                false,
            ),
            (r#"command: "goto" parameters: "hud.html"#, false),
            ("", false),
            ("command: \"g\"", false),
        ] {
            assert_eq!(drives(text), wanted, "{text}");
        }
        // SAFETY: nothing is read where there is no string.
        assert!(!unsafe { is_the_drive(0) });
    }
}
