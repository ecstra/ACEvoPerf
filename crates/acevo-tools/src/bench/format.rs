//! What a texel's bytes stand for, so a difference nobody can see is told
//! from one that shows.

/// The formats of the pictures that differ a little between two runs of the
/// same shaders, all of them floating point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Four or two or one number of 32 or 16 bits.
    Float32x4,
    Float16x4,
    Float16x2,
    Float16,
    /// Red and green in 11 bits and blue in 10, with no sign.
    Float11,
    /// Any other, where every difference counts.
    Exact,
}

/// How far a texel's largest difference may go before it shows, as a share
/// of its brightest channel.
const SHOWS: f32 = 0.1;

/// Added to that channel, so two shades of black are alike.
const BLACK: f32 = 0.001;

impl Format {
    /// The format of a picture from its file's ending, `dxgi` and Direct3D's
    /// number for it.
    pub fn of(file: &str) -> Format {
        match file.rsplit_once(".dxgi").map(|(_, number)| number) {
            Some("2") => Format::Float32x4,
            Some("10") => Format::Float16x4,
            Some("26") => Format::Float11,
            Some("34") => Format::Float16x2,
            Some("54") => Format::Float16,
            _ => Format::Exact,
        }
    }

    /// Whether the difference between two texels shows.
    pub fn shows(self, one: &[u8], other: &[u8]) -> bool {
        if one == other {
            return false;
        }
        let (Some(one), Some(other)) = (self.channels(one), self.channels(other)) else {
            return true;
        };
        let both = || one.iter().zip(&other);
        if both().any(|(one, other)| !one.is_finite() || !other.is_finite()) {
            return true;
        }
        let furthest = both().fold(0.0_f32, |far, (one, other)| far.max((one - other).abs()));
        let brightest = both().fold(0.0_f32, |bright, (one, other)| {
            bright.max(one.abs()).max(other.abs())
        });
        furthest > SHOWS * (brightest + BLACK)
    }

    /// A texel's channels, the ones it has not at 0. Nothing for a format
    /// that is not read or bytes that are not one texel of it.
    fn channels(self, texel: &[u8]) -> Option<[f32; 4]> {
        let halves = |count: usize| {
            let (pairs, rest) = texel.as_chunks::<2>();
            (pairs.len() == count && rest.is_empty()).then(|| {
                let mut channels = [0.0; 4];
                for (channel, pair) in channels.iter_mut().zip(pairs) {
                    *channel = half(u16::from_le_bytes(*pair));
                }
                channels
            })
        };
        match self {
            Format::Float32x4 => {
                let (wholes, _) = texel.as_chunks::<4>();
                let wholes: &[[u8; 4]; 4] = wholes.try_into().ok()?;
                Some(wholes.map(f32::from_le_bytes))
            }
            Format::Float16x4 => halves(4),
            Format::Float16x2 => halves(2),
            Format::Float16 => halves(1),
            Format::Float11 => {
                let bits = u32::from_le_bytes(texel.try_into().ok()?);
                let part = |at: u32, mantissa: u32| {
                    let mask = (1 << (mantissa + 5)) - 1;
                    let part = u16::try_from((bits >> at) & mask).ok()?;
                    Some(small(part, mantissa))
                };
                Some([part(0, 6)?, part(11, 6)?, part(22, 5)?, 0.0])
            }
            Format::Exact => None,
        }
    }
}

/// A 16 bit float's value.
fn half(bits: u16) -> f32 {
    let size = small(bits & 0x7FFF, 10);
    if bits & 0x8000 == 0 { size } else { -size }
}

/// The value of a float with no sign, five bits of exponent and as many of
/// mantissa as said.
fn small(bits: u16, mantissa: u32) -> f32 {
    let exponent = i32::from(bits >> mantissa);
    let steps = f32::from(1_u16 << mantissa);
    let part = f32::from(bits & ((1 << mantissa) - 1)) / steps;
    match exponent {
        0 => part * 2.0_f32.powi(-14),
        31 if part == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + part) * 2.0_f32.powi(exponent - 15),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_s_ending_is_direct3d_s_number() {
        for (file, format) in [
            ("0.dxgi2", Format::Float32x4),
            ("1.dxgi10", Format::Float16x4),
            ("12.dxgi26", Format::Float11),
            ("3.dxgi34", Format::Float16x2),
            ("4.dxgi54", Format::Float16),
            ("5.dxgi41", Format::Exact),
            ("6.dxgi28", Format::Exact),
            ("7.bin", Format::Exact),
            ("dxgi26", Format::Exact),
        ] {
            assert_eq!(Format::of(file), format, "{file}");
        }
    }

    #[test]
    fn halves_are_read_as_their_values() {
        for (bits, value) in [
            (0x3C00, 1.0),
            (0xC000, -2.0),
            (0x3555, 0.333_251_95),
            (0x7BFF, 65504.0),
            (0x0001, 5.960_464_5e-8),
            (0x0400, 6.103_515_6e-5),
            (0x8000, 0.0),
        ] {
            assert_eq!(half(bits), value, "{bits:#x}");
        }
        assert!(half(0x7C00).is_infinite() && half(0x7E00).is_nan());
    }

    #[test]
    fn the_short_floats_of_a_colour_are_read_as_their_values() {
        // One, a half and two.
        let colour: u32 = 0x3C0 | 0x380 << 11 | 0x200 << 22;
        assert_eq!(
            Format::Float11.channels(&colour.to_le_bytes()),
            Some([1.0, 0.5, 2.0, 0.0])
        );
        let mantissas: u32 = 0x3C1 | 0x3E0 << 11 | 0x1E1 << 22;
        assert_eq!(
            Format::Float11.channels(&mantissas.to_le_bytes()),
            Some([1.015_625, 1.5, 1.031_25, 0.0])
        );
    }

    #[test]
    fn each_format_reads_its_channels() {
        let halves: Vec<u8> = [0x3C00_u16, 0x4000, 0x4200, 0x4400]
            .iter()
            .flat_map(|half| half.to_le_bytes())
            .collect();
        assert_eq!(
            Format::Float16x4.channels(&halves),
            Some([1.0, 2.0, 3.0, 4.0])
        );
        assert_eq!(
            Format::Float16x2.channels(&halves[..4]),
            Some([1.0, 2.0, 0.0, 0.0])
        );
        assert_eq!(
            Format::Float16.channels(&halves[..2]),
            Some([1.0, 0.0, 0.0, 0.0])
        );
        let wide: Vec<u8> = [1.5_f32, -2.0, 0.25, 8.0]
            .iter()
            .flat_map(|number| number.to_le_bytes())
            .collect();
        assert_eq!(
            Format::Float32x4.channels(&wide),
            Some([1.5, -2.0, 0.25, 8.0])
        );
        for (format, bytes) in [
            (Format::Exact, &halves[..4]),
            (Format::Float16, &halves[..4]),
            (Format::Float16x4, &halves[..4]),
            (Format::Float11, &halves[..2]),
        ] {
            assert_eq!(format.channels(bytes), None, "{format:?}");
        }
    }

    /// Whether two texels of four numbers show a difference.
    fn shows(one: [f32; 4], other: [f32; 4]) -> bool {
        let bytes = |texel: [f32; 4]| texel.map(f32::to_le_bytes).concat();
        Format::Float32x4.shows(&bytes(one), &bytes(other))
    }

    #[test]
    fn a_tenth_of_the_brightest_channel_shows() {
        let texel = [1.0, 0.5, 0.0, 0.0];
        assert!(!shows(texel, texel));
        assert!(!shows(texel, [0.91, 0.5, 0.0, 0.0]));
        assert!(shows(texel, [0.89, 0.5, 0.0, 0.0]));
        assert!(shows(texel, [1.0, 0.5, 0.0, 0.2]));
        assert!(!shows(texel, [1.0, 0.45, 0.05, 0.0]));
        assert!(shows([0.89, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]));
        assert!(shows([-1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]));
    }

    #[test]
    fn a_difference_right_at_the_limit_does_not_show() {
        let limit = SHOWS * (1.0 + BLACK);
        assert!(!shows([1.0, 0.0, 0.0, 0.0], [1.0, limit, 0.0, 0.0]));
        assert!(shows(
            [1.0, 0.0, 0.0, 0.0],
            [1.0, limit.next_up(), 0.0, 0.0]
        ));
    }

    #[test]
    fn two_shades_of_black_are_alike() {
        assert!(!shows([0.0; 4], [0.000_05, 0.0, 0.0, 0.0]));
        assert!(shows([0.0; 4], [0.001, 0.0, 0.0, 0.0]));
    }

    #[test]
    fn a_number_that_is_none_always_shows() {
        let one = [1.0, 0.0, 0.0, 0.0];
        assert!(shows(one, [f32::NAN, 0.0, 0.0, 0.0]));
        assert!(shows([1.0, 0.0, f32::INFINITY, 0.0], one));
        assert!(!shows([f32::NAN; 4], [f32::NAN; 4]));
    }

    #[test]
    fn every_difference_of_an_exact_picture_shows() {
        assert!(Format::Exact.shows(&[1, 0, 0, 0], &[2, 0, 0, 0]));
        assert!(!Format::Exact.shows(&[1, 0, 0, 0], &[1, 0, 0, 0]));
    }
}
