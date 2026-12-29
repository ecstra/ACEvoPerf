//! A shader that shades no corner, so a picture shows what the shading adds.
//! Its source is `unshaded.hlsl`.

/// The compiled shader, ready for Direct3D.
pub(crate) static UNSHADED: &[u8] = include_bytes!("unshaded.dxil");

#[cfg(test)]
mod tests {
    use acevo_hook::software_gpu::painter::{Painter, Picture};

    use super::*;

    #[test]
    fn every_pixel_keeps_all_of_its_light() {
        let mut picture = Picture::empty(24, 16, 1);
        let painter = Painter::new(UNSHADED, 0).unwrap();
        painter.run([3, 2], &[], &[], &mut picture).unwrap();
        assert_eq!(picture.texels, [1.0; 24 * 16]);
    }
}
