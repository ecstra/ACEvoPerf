//! Holds the pictures of one run against another's, texel by texel.

use crate::bench::format::Format;
use crate::bench::report::Difference;

/// One picture the player saved, a line of its `pictures.csv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub file: String,
    pub width: usize,
    pub height: usize,
    /// The bytes a texel takes.
    pub texel: usize,
    /// The game's own name for the texture, with a number after it from the
    /// second one of that name on.
    pub name: String,
}

impl Picture {
    pub fn texels(&self) -> usize {
        self.width.saturating_mul(self.height)
    }
}

/// A line of the player's list that does not read.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("line {0} of the player's list of pictures does not read")]
pub struct BadList(usize);

/// The list's first line.
const HEAD: &str = "file,width,height,texel,name";

/// Reads `pictures.csv`, whose last column is the name and may hold commas.
pub fn read_list(text: &str) -> Result<Vec<Picture>, BadList> {
    let mut lines = text.lines();
    if lines.next() != Some(HEAD) {
        return Err(BadList(1));
    }
    lines
        .enumerate()
        .map(|(index, line)| read_line(line).ok_or(BadList(index + 2)))
        .collect()
}

fn read_line(line: &str) -> Option<Picture> {
    let mut parts = line.splitn(5, ',');
    let file = parts.next()?.to_owned();
    let mut number = || parts.next()?.parse::<usize>().ok().filter(|&size| size > 0);
    Some(Picture {
        file,
        width: number()?,
        height: number()?,
        texel: number()?,
        name: parts.next()?.to_owned(),
    })
}

/// How far this picture lies from another run's of the same thing.
pub fn difference(picture: &Picture, one: &[u8], other: &[u8]) -> Difference {
    let texel = picture.texel;
    let format = Format::of(&picture.file);
    let shown = one
        .chunks(texel)
        .zip(other.chunks(texel))
        .filter(|(one, other)| format.shows(one, other))
        .count();
    Difference {
        any: differing(one, other, texel),
        shown: shown + one.len().abs_diff(other.len()) / texel,
    }
}

/// How many texels of a depth picture are empty where the game's own last
/// frame had something near. The camera cannot uncover that much sky in one
/// frame, so a replay with many of them lacks something the game drew.
pub fn holes(last: &[u8], now: &[u8]) -> usize {
    let depths = |picture: &[u8]| -> Vec<f32> {
        let (texels, _) = picture.as_chunks::<4>();
        texels.iter().copied().map(f32::from_le_bytes).collect()
    };
    depths(last)
        .into_iter()
        .zip(depths(now))
        .filter(|&(last, now)| last > NEAR && now <= 0.0)
        .count()
}

/// The depth of 50 m, which is a tenth over the metres. Nothing drawn is 0.
const NEAR: f32 = 0.1 / 50.0;

/// How many texels differ between two pictures. What one has more of than
/// the other differs too.
fn differing(one: &[u8], other: &[u8], texel: usize) -> usize {
    let both = one
        .chunks(texel)
        .zip(other.chunks(texel))
        .filter(|(one, other)| one != other)
        .count();
    both + one.len().abs_diff(other.len()) / texel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_s_list_is_read_with_names_that_hold_commas() {
        let text = "file,width,height,texel,name\n0.bin,1443,812,4,depthResolveTarget\n\
                    12.bin,8,4,16,a, b #0 2\n";
        assert_eq!(
            read_list(text).unwrap(),
            [
                Picture {
                    file: "0.bin".to_owned(),
                    width: 1443,
                    height: 812,
                    texel: 4,
                    name: "depthResolveTarget".to_owned(),
                },
                Picture {
                    file: "12.bin".to_owned(),
                    width: 8,
                    height: 4,
                    texel: 16,
                    name: "a, b #0 2".to_owned(),
                },
            ]
        );
        assert_eq!(read_list("file,width,height,texel,name\n"), Ok(Vec::new()));
    }

    #[test]
    fn a_line_that_does_not_read_is_named() {
        let head = "file,width,height,texel,name\n0.bin,1,1,4,a\n";
        for bad in ["1.bin,2,3,4", "1.bin,2,x,4,b", "1.bin,2,3,0,b", ""] {
            assert_eq!(
                read_list(&format!("{head}{bad}\n")),
                Err(BadList(3)),
                "{bad:?}"
            );
        }
        assert_eq!(read_list(""), Err(BadList(1)));
        assert_eq!(read_list("0.bin,1,1,4,a\n"), Err(BadList(1)));
    }

    #[test]
    fn a_texel_differs_once_however_many_of_its_bytes_do() {
        let one = [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2];
        for (other, texel, expected) in [
            ([0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2], 4, 0),
            ([9, 9, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2], 4, 1),
            ([9, 9, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2], 1, 2),
            ([0, 0, 0, 9, 9, 1, 1, 1, 2, 2, 2, 9], 4, 3),
            ([0, 0, 0, 9, 9, 1, 1, 1, 2, 2, 2, 9], 12, 1),
        ] {
            assert_eq!(differing(&one, &other, texel), expected, "{other:?}");
        }
    }

    #[test]
    fn a_picture_has_as_many_texels_as_its_sides_make() {
        let list = read_list("file,width,height,texel,name\n0.dxgi41,1443,812,4,depth\n").unwrap();
        assert_eq!(list[0].texels(), 1_171_716);
    }

    #[test]
    fn a_picture_s_format_says_which_differences_show() {
        let picture = |file: &str| Picture {
            file: file.to_owned(),
            width: 3,
            height: 1,
            texel: 2,
            name: "p".to_owned(),
        };
        let halves = |all: [u16; 3]| all.map(u16::to_le_bytes).concat();
        let one = halves([0x3C00, 0x3C00, 0x3C00]);
        // The same, a thousandth more and twice as much.
        let other = halves([0x3C00, 0x3C01, 0x4000]);
        assert_eq!(
            difference(&picture("0.dxgi54"), &one, &other),
            Difference { any: 2, shown: 1 }
        );
        assert_eq!(
            difference(&picture("0.dxgi56"), &one, &other),
            Difference { any: 2, shown: 2 }
        );
        assert_eq!(
            difference(&picture("0.dxgi54"), &one, &one[..2]),
            Difference { any: 2, shown: 2 }
        );
    }

    #[test]
    fn a_hole_is_nothing_where_the_last_frame_had_something_near() {
        // The depth is a tenth over the metres, and nothing is 0.
        let depth = |metres: &[f32]| -> Vec<u8> {
            metres
                .iter()
                .flat_map(|&metres| (if metres == 0.0 { 0.0 } else { 0.1 / metres }).to_le_bytes())
                .collect()
        };
        let last = depth(&[5.0, 49.0, 51.0, 0.0, 5.0, 5.0]);
        let now = depth(&[0.0, 0.0, 0.0, 0.0, 5.0, 900.0]);
        assert_eq!(holes(&last, &now), 2);
        assert_eq!(holes(&now, &now), 0);
        // near ends at 50 m
        assert_eq!(holes(&depth(&[50.0]), &depth(&[0.0])), 0);
    }

    #[test]
    fn what_one_picture_has_more_of_differs() {
        assert_eq!(differing(&[1; 8], &[1; 4], 4), 1);
        assert_eq!(differing(&[1; 4], &[1; 12], 4), 2);
        assert_eq!(differing(&[], &[1; 4], 4), 1);
    }
}
