//! A finished picture's texels as the card holds them, turned into blue,
//! green and red of a byte each.

use engine::sys::d3d12::{
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_FORMAT_R10G10B10A2_UNORM,
};

/// The bytes a texel takes in each format read here.
pub(super) const TEXEL: usize = 4;

/// How a texel's colours lie in its four bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Red, green, blue and what covers, a byte each.
    RedFirst,
    /// Blue, green, red and what covers, a byte each.
    BlueFirst,
    /// Ten bits each from the lowest on, red, green and blue.
    TenBits,
}

impl Kind {
    /// The kind of a `DXGI_FORMAT`, nothing for one a swap chain of the
    /// game's was never seen with.
    pub(super) fn of(format: u32) -> Option<Kind> {
        match format {
            DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => Some(Kind::RedFirst),
            DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => Some(Kind::BlueFirst),
            DXGI_FORMAT_R10G10B10A2_UNORM => Some(Kind::TenBits),
            _ => None,
        }
    }

    /// The blue, green and red of one texel.
    pub(super) fn colours(self, texel: [u8; TEXEL]) -> [u8; 3] {
        let [one, two, three, _] = texel;
        match self {
            Kind::RedFirst => [three, two, one],
            Kind::BlueFirst => [one, two, three],
            Kind::TenBits => {
                let bits = u32::from_le_bytes(texel);
                // the upper eight of the ten bits that start at `first`
                let colour = |first: u32| {
                    let [colour, ..] = (bits >> first >> 2).to_le_bytes();
                    colour
                };
                [colour(20), colour(10), colour(0)]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_format_gives_blue_green_and_red() {
        let ten = |red: u32, green: u32, blue: u32| {
            (red | green << 10 | blue << 20 | 3 << 30).to_le_bytes()
        };
        for (format, texel, colours) in [
            (DXGI_FORMAT_R8G8B8A8_UNORM, [10, 20, 30, 255], [30, 20, 10]),
            (DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, [1, 2, 3, 0], [3, 2, 1]),
            (DXGI_FORMAT_B8G8R8A8_UNORM, [10, 20, 30, 255], [10, 20, 30]),
            (DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, [1, 2, 3, 0], [1, 2, 3]),
            (
                DXGI_FORMAT_R10G10B10A2_UNORM,
                ten(1023, 512, 0),
                [0, 128, 255],
            ),
            (DXGI_FORMAT_R10G10B10A2_UNORM, ten(0, 0, 1023), [255, 0, 0]),
            (DXGI_FORMAT_R10G10B10A2_UNORM, ten(4, 1023, 7), [1, 255, 1]),
        ] {
            let kind = Kind::of(format).unwrap();
            assert_eq!(kind.colours(texel), colours, "format {format}");
        }
    }

    #[test]
    fn another_format_is_not_read() {
        // floats of 16 bits, a depth and nothing
        for format in [10, 41, 0] {
            assert_eq!(Kind::of(format), None, "format {format}");
        }
    }
}
