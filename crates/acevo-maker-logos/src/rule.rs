//! Which pictures are makers' logos and how large one has to be, and what
//! that came to over a session.

use std::sync::atomic::{AtomicU64, Ordering};

use acevo_hook::texture_making::Picture;

/// The longest side a logo needs, in texels. The page draws one at 6 rem and
/// the chosen one at 8, and a rem is a 67.5th of the window's height at most.
/// So that is 192 and 256 pixels on a screen 2,160 high.
const ENOUGH: u32 = 256;

/// How many of its finest levels a picture does without.
pub fn leave_out(picture: &Picture<'_>) -> u32 {
    if !is_a_logo(picture.name) {
        return 0;
    }
    let mut side = picture.width.max(picture.height);
    let mut out = 0;
    while side > ENOUGH && out < picture.levels.saturating_sub(1) {
        side /= 2;
        out += 1;
    }
    out
}

/// Whether this is the file of a maker's logo,
/// `branding\oem\<maker>\badge.texture` in whatever folder. The game takes
/// both kinds of slash and any case.
fn is_a_logo(name: &[u16]) -> bool {
    let mut parts = name.rsplit(|&letter| letter == u16::from(b'\\') || letter == u16::from(b'/'));
    let mut next = || parts.next().unwrap_or_default();
    let (file, maker) = (next(), next());
    let (makers, brands) = (next(), next());
    (is(file, "badge.texture") || is(file, "badge"))
        && !maker.is_empty()
        && is(makers, "oem")
        && is(brands, "branding")
}

/// Whether these letters are `plain`, in small ones or large ones.
fn is(letters: &[u16], plain: &str) -> bool {
    letters.len() == plain.len()
        && letters.iter().zip(plain.bytes()).all(|(&letter, wanted)| {
            u8::try_from(letter).is_ok_and(|letter| letter.eq_ignore_ascii_case(&wanted))
        })
}

/// What a session's loading threads made smaller.
#[derive(Debug, Default)]
pub struct Totals {
    logos: AtomicU64,
}

impl Totals {
    pub const fn new() -> Totals {
        Totals {
            logos: AtomicU64::new(0),
        }
    }

    /// A logo is made without so many levels, and the line for the log where
    /// it is the session's first.
    pub fn count(&self, picture: &Picture<'_>, levels: u32) -> Option<String> {
        if self.logos.fetch_add(1, Ordering::Relaxed) > 0 {
            return None;
        }
        let Picture { width, height, .. } = *picture;
        let small = |side: u32| side.checked_shr(levels).unwrap_or(0).max(1);
        Some(format!(
            "the first logo of a car maker is loaded at {} by {} texels in place of {width} by {height}",
            small(width),
            small(height)
        ))
    }

    /// The line for the summary.
    pub fn summary(&self) -> String {
        format!(
            "{} times the logo of a car maker was loaded no larger than any screen draws it",
            self.logos.load(Ordering::Relaxed)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGO: &str = r"uiresources\branding\oem\porsche\badge.texture";

    fn out(name: &str, width: u32, height: u32, levels: u32) -> u32 {
        let name: Vec<u16> = name.encode_utf16().collect();
        leave_out(&Picture {
            name: &name,
            width,
            height,
            levels,
        })
    }

    #[test]
    fn a_logo_begins_at_the_level_no_screen_draws_larger() {
        for (width, height, levels, wanted) in [
            (1_024, 1_024, 11, 2),
            (2_048, 2_048, 12, 3),
            (512, 512, 10, 1),
            // the longer side counts
            (1_024, 256, 11, 2),
            (64, 1_024, 11, 2),
            (257, 200, 9, 1),
            // small enough as it is
            (256, 256, 9, 0),
            (128, 128, 8, 0),
            (0, 0, 0, 0),
            // the coarsest level it has always stays
            (1_024, 1_024, 1, 0),
            (1_024, 1_024, 2, 1),
            (1_024, 1_024, 0, 0),
        ] {
            assert_eq!(
                out(LOGO, width, height, levels),
                wanted,
                "{width} by {height}"
            );
        }
    }

    #[test]
    fn only_a_maker_s_logo_is_one() {
        for name in [
            LOGO,
            "uiresources/branding/oem/porsche/badge.texture",
            r"uiresources\branding/oem/porsche/badge.texture",
            r"UIResources\Branding\OEM\Mercedes_Benz\Badge.Texture",
            r"c:\game\uiresources\branding\oem\bmw\badge",
            r"branding\oem\citroën\badge.texture",
        ] {
            assert_eq!(out(name, 1_024, 1_024, 11), 2, "{name}");
        }
        for name in [
            "",
            "badge.texture",
            r"uiresources\branding\oem\porsche\logo.texture",
            r"uiresources\branding\oem\porsche\badge.texturemips",
            r"uiresources\branding\oem\badge.texture",
            r"uiresources\branding\oem\\badge.texture",
            r"uiresources\branding\tyres\porsche\badge.texture",
            r"uiresources\other\oem\porsche\badge.texture",
            r"content\cars\ks_porsche\textures\badge.texture",
            // letters that only look like the plain ones in their lower half
            "uiresources\\branding\\oem\\porsche\\\u{162}adge.texture",
        ] {
            assert_eq!(out(name, 1_024, 1_024, 11), 0, "{name}");
        }
    }

    #[test]
    fn the_log_hears_of_the_first_and_the_summary_of_all() {
        let totals = Totals::new();
        assert_eq!(
            totals.summary(),
            "0 times the logo of a car maker was loaded no larger than any screen draws it"
        );
        let picture = Picture {
            name: &[],
            width: 1_024,
            height: 2,
            levels: 11,
        };
        assert_eq!(
            totals.count(&picture, 2).unwrap(),
            "the first logo of a car maker is loaded at 256 by 1 texels in place of 1024 by 2"
        );
        assert_eq!(totals.count(&picture, 2), None);
        assert_eq!(
            totals.summary(),
            "2 times the logo of a car maker was loaded no larger than any screen draws it"
        );
    }
}
