//! Which textures of the player's own car nobody sees at their finest, told
//! by the folders the game keeps them in. A driver sits in the car in a suit
//! of 4,096 texels, a clean car has its maps for dirt and damage at hand,
//! and the patterns of suede and noise lie finer on it than a pixel.

/// Whether nobody sees this texture of the player's car at its finest, by
/// its path in the game's package.
pub(crate) fn is_hidden(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let is_glass = path.contains(r"\glass\") || path.contains("windshield");
    path.starts_with(r"content\characters\")
        || path.starts_with(r"content\cars\")
            && !is_glass
            && [
                r"\damage_dirt\",
                r"\textures\alcantara\",
                r"\textures\noise\",
            ]
            .iter()
            .any(|folder| path.contains(folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_driver_the_dirt_and_the_fine_patterns_are_hidden() {
        for path in [
            r"content\characters\2_suits\suit_2\texture\Suit_2_NM.texture",
            r"content\characters\0_driver\male_body\textures\Body_Male_1_C.texture",
            r"content\characters\3_gloves\gloves_2\textures\Gloves_2_D.texture",
            r"content\characters\4_shoes\shoes_1\textures\Shoes_1_NM.texture",
            r"content\characters\1_helmets\helmet_2\textures\Helmet_2_R.texture",
            r"content\cars\ks_ferrari_296_gt3\textures\damage_dirt\Dirt_Map.texture",
            r"content\cars\ks_ferrari_296_gt3\textures\damage_dirt\Damage_NM.texture",
            r"content\cars\common_assets\textures\alcantara\T_Alcantara_Cloth_N.texture",
            r"content\cars\common_assets\textures\noise\detail_noise_mechanical_M.texture",
            // the game writes its paths in either case
            r"CONTENT\CARS\KS_BMW_M4_GT3\TEXTURES\DAMAGE_DIRT\DAMAGE_MAP.TEXTURE",
        ] {
            assert!(is_hidden(path), "{path}");
        }
    }

    #[test]
    fn what_the_player_looks_at_or_through_is_not() {
        for path in [
            r"content\cars\ks_ferrari_296_gt3\skins\design_1\EXT_Skin_C.texture",
            r"content\cars\ks_ferrari_296_gt3\textures\EXT_Rim_NM.texture",
            r"content\cars\ks_ferrari_296_gt3\textures\EXT_Lights_F_1.texture",
            r"content\cars\ks_ferrari_296_gt3\textures\INT_Decals_C.texture",
            r"content\cars\common_assets\parts\tyres\textures\common\Tyre_Scuff_NM.texture",
            r"content\cars\common_assets\textures\carbon\T_CarbonFiber_Twill_AN.texture",
            // dirt on the glass is right before the eyes
            r"content\cars\common_assets\glass\damage_dirt\Windows_Dirt.texture",
            r"content\cars\common_assets\glass\damage_dirt\INT_Windshield_Wet.texture",
            r"content\cars\ks_ferrari_296_gt3\textures\damage_dirt\INT_Windshield_Dirt.texture",
            // the world has folders of these names too
            r"content\tracks\common_assets\textures\fabric\alcantara\alcantara_albedo.texture",
            r"content\tracks\common_assets\textures\noise\full_detail_mask.texture",
            r"content\tracks\eifel\characters\sign.texture",
            // a path that could not be read
            "",
        ] {
            assert!(!is_hidden(path), "{path}");
        }
    }
}
