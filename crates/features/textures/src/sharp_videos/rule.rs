//! Which textures are the sheets of a video, and what goes of one.

use crate::shared::making::{Cut, Picture};

/// The sheets the game shows picture by picture on something that stands
/// beside the road, a big screen, a board whose advert changes and the sign
/// that shows a face to whoever drives too fast.
const SHEETS: [&str; 3] = [
    r"content\tracks\common_assets\textures\flipbooks\led_evo_4096_64f.texture",
    r"content\tracks\eifel\objects\props\ads\adenau\textures\signage_ad_15x10_2_flipbook.texture",
    r"content\tracks\common_assets\meshes\props\road_signs\speed_face\face_flipbook.texture",
];

/// All levels of a sheet but the finest, and nothing of any other picture.
pub fn leave_out(picture: &Picture<'_>) -> Cut {
    let is_a_sheet = SHEETS.iter().any(|sheet| is(picture.name, sheet));
    Cut {
        finest: 0,
        coarsest: if is_a_sheet {
            picture.levels.saturating_sub(1)
        } else {
            0
        },
    }
}

/// Whether this is the path, with either kind of slash and in any case, as
/// the game takes them.
fn is(name: &[u16], path: &str) -> bool {
    name.len() == path.len()
        && name.iter().zip(path.bytes()).all(|(&letter, wanted)| {
            let letter = u8::try_from(letter).unwrap_or(0);
            letter.eq_ignore_ascii_case(&wanted) || (letter == b'/' && wanted == b'\\')
        })
}

/// The line for the log on a sheet made in one size.
pub fn line(picture: &Picture<'_>) -> String {
    let name = String::from_utf16_lossy(picture.name);
    let file = name.rsplit(['\\', '/']).next().unwrap_or_default();
    format!(
        "the video {file} is made in its finest size alone, {} by {}, of {}",
        picture.width, picture.height, picture.levels
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(name: &str, levels: u32) -> Cut {
        let name: Vec<u16> = name.encode_utf16().collect();
        leave_out(&Picture {
            name: &name,
            width: 2_048,
            height: 2_048,
            levels,
        })
    }

    #[test]
    fn a_sheet_keeps_its_finest_level_alone() {
        for (sheet, levels) in SHEETS.into_iter().zip([3, 11, 10]) {
            for name in [
                sheet.to_owned(),
                sheet.replace('\\', "/"),
                sheet.to_uppercase(),
            ] {
                let all_but_one = Cut {
                    finest: 0,
                    coarsest: levels - 1,
                };
                assert_eq!(out(&name, levels), all_but_one, "{name}");
            }
        }
        // one with a single level stays as it is
        assert_eq!(out(SHEETS[0], 1), Cut::default());
        assert_eq!(out(SHEETS[0], 0), Cut::default());
    }

    #[test]
    fn every_other_picture_keeps_all() {
        for name in [
            "",
            r"content\tracks\common_assets\textures\flipbooks\led_siati_4096_64f.texture",
            r"content\tracks\common_assets\textures\flipbooks\led_evo_4096_64f.texturemips",
            r"content\tracks\common_assets\textures\flipbooks\led_evo_4096_64f.textura",
            r"tracks\common_assets\textures\flipbooks\led_evo_4096_64f.texture",
            r"content|tracks\common_assets\textures\flipbooks\led_evo_4096_64f.texture",
            // a letter that only looks like the plain one in its lower half
            "\u{163}ontent\\tracks\\common_assets\\textures\\flipbooks\\led_evo_4096_64f.texture",
        ] {
            assert_eq!(out(name, 3), Cut::default(), "{name}");
        }
        // a slash the wrong way round stands for no other letter
        let slashed = SHEETS[0].replace('c', "/");
        assert_eq!(out(&slashed, 3), Cut::default());
    }

    #[test]
    fn the_log_names_the_video_and_its_size() {
        let name: Vec<u16> = SHEETS[1].encode_utf16().collect();
        let picture = Picture {
            name: &name,
            width: 1_024,
            height: 512,
            levels: 11,
        };
        assert_eq!(
            line(&picture),
            "the video signage_ad_15x10_2_flipbook.texture is made in its finest size alone, 1024 by 512, of 11"
        );
    }
}
