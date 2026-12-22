//! The bench. It plays captured frames with the game's shaders and with ours
//! and compares every picture the frame drew.

pub mod compare;
pub mod format;
pub mod inject;
pub mod report;
pub mod work;

/// Whether a frame may have this name, which is a folder's name too.
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-')
}

/// The newest of the versions PIX is installed in, each a folder's name such
/// as `2612.15`.
pub fn newest_version<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    names
        .into_iter()
        .filter_map(|name| {
            let numbers: Option<Vec<u32>> = name.split('.').map(|part| part.parse().ok()).collect();
            Some((numbers?, name))
        })
        .max()
        .map(|(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_s_name_is_letters_digits_and_hyphens() {
        for good in ["free-roam-parked", "rain2", "N"] {
            assert!(is_name(good), "{good}");
        }
        for bad in ["", "a b", "..", "a/b", "a\\b", "C:x", "é"] {
            assert!(!is_name(bad), "{bad}");
        }
    }

    #[test]
    fn the_newest_pix_is_the_highest_number_and_not_the_last_name() {
        assert_eq!(
            newest_version(["2612.9", "2612.15", "2509.25", "Preview"]),
            Some("2612.15")
        );
        assert_eq!(newest_version(["2701.1", "2612.15"]), Some("2701.1"));
        assert_eq!(newest_version(["docs", ""]), None);
    }
}
