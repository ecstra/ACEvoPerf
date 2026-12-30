//! Which textures are the drawings fans painted on the road of the
//! Nordschleife, told by the names the game gives them. Each is a strip of
//! 1,024 by 4,096 texels along the road. The graphics card never reports
//! one, and by its longer side it would be left with a quarter of its width.
//! The road's own textures are of the same kind and many, so nothing but the
//! name tells one. Paint on other tracks is of a kind the card reports.

/// The folder they lie in, among all else of the track's own.
const FOLDER: &str = r"content\tracks\nurburgring\content\textures\";

/// How their names begin, which is what they are or the corner they lie in.
const NAMES: [&str; 6] = [
    "graffiti_",
    "scritte",
    "eiskurve",
    "eschbach",
    "pflantzgarten",
    "wippermann",
];

/// Whether this is a drawing on the road, by its path in the game's package.
pub(crate) fn is_drawing(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    path.strip_prefix(FOLDER)
        .is_some_and(|name| NAMES.iter().any(|start| name.starts_with(start)))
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
            assert!(is_drawing(&path), "{path}");
            assert!(is_drawing(&path.to_uppercase()), "{path}");
        }
    }

    #[test]
    fn nothing_else_of_the_track_is_one() {
        for path in [
            r"content\tracks\nurburgring\content\textures\karussell_d.texture",
            r"content\tracks\nurburgring\content\textures\decal_park_2.texture",
            r"content\tracks\nurburgring\content\textures\old_graffiti_wall.texture",
            r"content\tracks\nurburgring\content\textures\nords_entrance_A.texture",
            r"content\tracks\nurburgring\content\textures\entrance_1.texture",
            r"content\tracks\nurburgring\content\materials\graffiti1.material",
            r"content\tracks\common_assets\textures\graffiti_wall.texture",
            r"graffiti_general_1.texture",
            "",
        ] {
            assert!(!is_drawing(path), "{path}");
        }
    }
}
