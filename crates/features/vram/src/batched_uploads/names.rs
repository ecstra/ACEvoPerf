//! Which textures are made in a quicker format, by the path of their file.
//! Only those that shaders read and nothing copies, since Direct3D takes the
//! graphics card away from a program that copies a texture into one of
//! another kind of format. The game's menus do copy theirs, such as the
//! pictures on a car's screens, so all but these two keep their own format.

/// Whether this is a picture of a car's windshield, on which the rain runs,
/// or the heights of a square of the ground,
/// `<car>\generated\windshield\baked<...>.texture` and
/// `<track>\generated\terrain\splatmap_<x>_<z>.texture`. The game takes both
/// kinds of slash and any case.
pub fn is_never_copied(path: &[u8]) -> bool {
    let path = path.to_ascii_lowercase();
    let mut parts = path.rsplit(|&letter| letter == b'\\' || letter == b'/');
    let (Some(file), Some(folder), Some(b"generated")) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    match folder {
        b"windshield" => matches!(file, b"bakednormals.texture" | b"bakedpositions.texture"),
        b"terrain" => file.starts_with(b"splatmap_"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_windshields_and_the_ground_s_heights_are_made_another_way() {
        for (path, is_made) in [
            (
                r"content\cars\ks_porsche_935\generated\windshield\bakedNormals.texture",
                true,
            ),
            (
                r"content\cars\ks_porsche_935/generated/windshield/bakedPositions.texture",
                true,
            ),
            (
                r"content\tracks\eifel\generated\terrain\splatmap_-2_3.texture",
                true,
            ),
            (
                r"CONTENT\TRACKS\EIFEL\GENERATED\TERRAIN\SPLATMAP_0_0.TEXTURE",
                true,
            ),
            // the menus copy these
            (
                r"content\cars\ks_abarth_695_biposto\displays\images\overlay_tyres_red.texture",
                false,
            ),
            (
                r"content\cars\ks_ktm_x_bow_gt2\textures\int_lcd_f.texture",
                false,
            ),
            // and the shadows of far things may go into the shadow map
            (
                r"content\tracks\brands_hatch\shadow_cache\shadow_12.texture",
                false,
            ),
            (
                r"content\tracks\eifel\generated\terrain\other.texture",
                false,
            ),
            (
                r"content\tracks\common_assets\textures\splatmap\image.texture",
                false,
            ),
            (
                r"content\cars\ks_porsche_935\generated\windshield\other.texture",
                false,
            ),
            (r"content\cars\windshield\bakedNormals.texture", false),
            ("bakedNormals.texture", false),
            ("", false),
        ] {
            assert_eq!(is_never_copied(path.as_bytes()), is_made, "{path}");
        }
    }
}
