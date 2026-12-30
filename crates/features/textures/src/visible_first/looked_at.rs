//! Which textures the driver looks right at though the graphics card never
//! reports one, told by the names the game gives them. They are the drawings
//! fans painted on the road of the Nordschleife, strips of 1,024 by 4,096
//! texels, and the videos on the screens beside the road, sheets of up to 64
//! pictures. By its longer side such a texture counts as far finer than it
//! looks, so a strip was left with a quarter of its width and a picture of a
//! video with 85 texels of 341.

/// The folder of the Nürburgring's own, among all else of the track.
const NURBURGRING: &str = r"content\tracks\nurburgring\content\textures\";

/// How the names of these begin there. Of a drawing it is what it is or the
/// corner it lies in, and the last two are the screens at the entrance.
const NAMES: [&str; 8] = [
    "graffiti_",
    "scritte",
    "eiskurve",
    "eschbach",
    "pflantzgarten",
    "wippermann",
    "entrance_1.",
    "entrance_2_flipbook.",
];

/// The videos that lie elsewhere, the big screen and a board in Adenau whose
/// advert changes.
const VIDEOS: [&str; 2] = [
    r"content\tracks\common_assets\textures\flipbooks\led_evo_4096_64f.texture",
    r"content\tracks\eifel\objects\props\ads\adenau\textures\signage_ad_15x10_2_flipbook.texture",
];

/// Whether this is one of them, by its path in the game's package.
pub(crate) fn is_looked_at(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let is_of_the_track = path
        .strip_prefix(NURBURGRING)
        .is_some_and(|name| NAMES.iter().any(|start| name.starts_with(start)));
    is_of_the_track || VIDEOS.contains(&path.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawings_of_every_corner_are_known() {
        for name in [
            "graffiti_general_1",
            "graffiti_general_2",
            "graffiti_brunnchen4_alpha",
            "graffiti_hatzenbach_1",
            "scritte1",
            "eiskurve",
            "eschbach2",
            "eschbach_entrance",
            "pflantzgarten1",
            "wippermann",
        ] {
            let path = format!(r"content\tracks\nurburgring\content\textures\{name}.texture");
            assert!(is_looked_at(&path), "{path}");
            assert!(is_looked_at(&path.to_uppercase()), "{path}");
        }
    }

    #[test]
    fn so_are_the_videos_beside_the_road() {
        for path in [
            r"content\tracks\nurburgring\content\textures\entrance_1.texture",
            r"content\tracks\nurburgring\content\textures\entrance_2_flipbook.texture",
            r"content\tracks\common_assets\textures\flipbooks\led_evo_4096_64f.texture",
            r"content\tracks\eifel\objects\props\ads\adenau\textures\signage_ad_15x10_2_flipbook.texture",
        ] {
            assert!(is_looked_at(path), "{path}");
            assert!(is_looked_at(&path.to_uppercase()), "{path}");
        }
    }

    #[test]
    fn nothing_else_of_the_track_is_one() {
        for path in [
            r"content\tracks\nurburgring\content\textures\karussell_d.texture",
            r"content\tracks\nurburgring\content\textures\decal_park_2.texture",
            r"content\tracks\nurburgring\content\textures\old_graffiti_wall.texture",
            r"content\tracks\nurburgring\content\textures\nords_entrance_A.texture",
            r"content\tracks\nurburgring\content\textures\entrance_10.texture",
            r"content\tracks\nurburgring\content\materials\graffiti1.material",
            r"content\tracks\common_assets\textures\graffiti_wall.texture",
            r"content\tracks\common_assets\textures\flipbooks\fire\fire.texture",
            r"content\tracks\eifel\objects\props\ads\adenau\textures\signage_ad_15x10_2.texture",
            r"graffiti_general_1.texture",
            "",
        ] {
            assert!(!is_looked_at(path), "{path}");
        }
    }
}
