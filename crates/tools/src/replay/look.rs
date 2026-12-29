//! Holds two pictures of the same moment against each other. Grain, wind and
//! the smoothing of edges move single texels in any two passes, so squares
//! of texels are compared, by their colour and by how much detail they hold.
//! A texture gone to mush keeps its colour and loses its detail.

use base::bmp::{Picture, TEXEL};

use crate::figures::{amount, mean};

/// The side of a square, in texels.
const SQUARE: usize = 16;

/// How far the mean of one colour may move, of 255.
const COLOUR: f64 = 8.0;

/// How far the detail may move, as the mean step from one texel to the next,
/// of 255, and as a share of the larger one.
const DETAIL: f64 = 2.0;
const DETAIL_SHARE: f64 = 0.4;

/// What differs between two pictures.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Whether each square differs, row by row.
    pub changed: Vec<bool>,
    /// How many squares a row has.
    pub across: usize,
    /// How far the brightness of a square lies from the other's on average,
    /// of 255.
    pub apart: f64,
}

impl Look {
    /// The share of the picture that differs.
    pub fn share(&self) -> f64 {
        let changed = self.changed.iter().filter(|&&changed| changed).count();
        amount(changed) / amount(self.changed.len().max(1))
    }
}

/// What the texels of one square add up to.
#[derive(Clone, Copy, Default)]
struct Square {
    colours: [u32; TEXEL],
    texels: u32,
    /// The steps in brightness from each texel to the next in its row.
    steps: u32,
    pairs: u32,
}

impl Square {
    fn add(&mut self, row: &[u8]) {
        let mut last: Option<u32> = None;
        for texel in row.as_chunks::<TEXEL>().0 {
            let mut bright = 0_u32;
            for (sum, &value) in self.colours.iter_mut().zip(texel) {
                *sum = sum.saturating_add(u32::from(value));
                bright = bright.saturating_add(u32::from(value));
            }
            self.texels = self.texels.saturating_add(1);
            if let Some(last) = last {
                self.steps = self.steps.saturating_add(bright.abs_diff(last));
                self.pairs = self.pairs.saturating_add(1);
            }
            last = Some(bright);
        }
    }

    fn colours(&self) -> [f64; TEXEL] {
        self.colours
            .map(|sum| f64::from(sum) / f64::from(self.texels.max(1)))
    }

    /// The mean step from one texel to the next, of 255.
    fn detail(&self) -> f64 {
        f64::from(self.steps) / 3.0 / f64::from(self.pairs.max(1))
    }

    fn differs(&self, other: &Square) -> bool {
        let moved = self
            .colours()
            .into_iter()
            .zip(other.colours())
            .any(|(one, other)| (one - other).abs() > COLOUR);
        let (one, other) = (self.detail(), other.detail());
        let step = (one - other).abs();
        moved || (step > DETAIL && step > DETAIL_SHARE * one.max(other))
    }
}

/// The squares of a picture, row by row.
fn squares(picture: &Picture, across: usize) -> Vec<Square> {
    let down = picture.height.div_ceil(SQUARE);
    let mut squares = vec![Square::default(); across.saturating_mul(down)];
    let row_bytes = picture.width.saturating_mul(TEXEL).max(1);
    let lines = squares.chunks_mut(across.max(1));
    let rows = picture.texels.chunks(row_bytes.saturating_mul(SQUARE));
    for (line, rows) in lines.zip(rows) {
        for row in rows.chunks(row_bytes) {
            for (square, texels) in line.iter_mut().zip(row.chunks(SQUARE * TEXEL)) {
                square.add(texels);
            }
        }
    }
    squares
}

/// Holds two pictures against each other, or nothing where their sizes
/// differ.
pub fn compare(old: &Picture, new: &Picture) -> Option<Look> {
    if (old.width, old.height) != (new.width, new.height) {
        return None;
    }
    let across = old.width.div_ceil(SQUARE);
    let (old, new) = (squares(old, across), squares(new, across));
    let pairs = || old.iter().zip(&new);
    let apart: Vec<f64> = pairs()
        .map(|(old, new)| (mean(&old.colours()) - mean(&new.colours())).abs())
        .collect();
    Some(Look {
        changed: pairs().map(|(old, new)| old.differs(new)).collect(),
        across,
        apart: mean(&apart),
    })
}

/// The old picture, the new one, and the new one with everything dark that
/// did not change, side by side. Both are of one size, as `compare` saw.
pub fn beside(old: &Picture, new: &Picture, look: &Look) -> Picture {
    let row_bytes = old.width.saturating_mul(TEXEL).max(1);
    let mut texels = Vec::with_capacity(old.texels.len().saturating_mul(3));
    let rows = old
        .texels
        .chunks(row_bytes)
        .zip(new.texels.chunks(row_bytes));
    for (y, (old, new)) in rows.enumerate() {
        texels.extend(old);
        texels.extend(new);
        let squares = look.changed.chunks(look.across.max(1)).nth(y / SQUARE);
        for (texels_of_square, &changed) in
            new.chunks(SQUARE * TEXEL).zip(squares.unwrap_or_default())
        {
            let dimmed = |&value: &u8| if changed { value } else { value / 4 };
            texels.extend(texels_of_square.iter().map(dimmed));
        }
    }
    Picture {
        width: old.width.saturating_mul(3),
        height: old.height,
        texels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of a flat colour with a pattern of the given strength.
    fn picture(width: usize, height: usize, colour: u8, pattern: u8) -> Picture {
        let mut texels = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let value = if (x + y) % 2 == 0 {
                    colour + pattern
                } else {
                    colour - pattern
                };
                texels.extend([value; TEXEL]);
            }
        }
        Picture {
            width,
            height,
            texels,
        }
    }

    /// Paints a square of texels in one colour.
    fn paint(picture: &mut Picture, left: usize, top: usize, side: usize, colour: [u8; 3]) {
        for y in top..top + side {
            for x in left..left + side {
                let at = (y * picture.width + x) * TEXEL;
                picture.texels[at..at + TEXEL].copy_from_slice(&colour);
            }
        }
    }

    fn changed(look: &Look) -> Vec<usize> {
        (0..look.changed.len())
            .filter(|&index| look.changed[index])
            .collect()
    }

    #[test]
    fn a_picture_against_itself_has_nothing_changed() {
        let one = picture(64, 48, 120, 20);
        let look = compare(&one, &one).unwrap();
        assert_eq!(look.across, 4);
        assert_eq!(look.changed.len(), 12);
        assert_eq!(changed(&look), []);
        assert!(look.share() <= 0.0);
    }

    #[test]
    fn a_thing_planted_on_purpose_is_found_where_it_is() {
        let old = picture(64, 48, 120, 0);
        let mut new = old.clone();
        // a red thing over the third square of the second row
        paint(&mut new, 32, 16, 16, [120, 120, 220]);
        let look = compare(&old, &new).unwrap();
        assert_eq!(changed(&look), [6]);
        assert!((look.share() - 1.0 / 12.0).abs() < 1e-9);
        // 100 of one colour of three in one square of twelve
        assert!((look.apart - 100.0 / 36.0).abs() < 1e-9);
    }

    #[test]
    fn a_pattern_nobody_sees_is_no_detail() {
        // steps of two in 255 on one side and none on the other
        let flat = picture(16, 16, 120, 0);
        let faint = picture(16, 16, 120, 1);
        assert_eq!(changed(&compare(&flat, &faint).unwrap()), []);
        let seen = picture(16, 16, 120, 2);
        assert_eq!(changed(&compare(&flat, &seen).unwrap()), [0]);
    }

    #[test]
    fn a_texture_gone_to_mush_is_found_though_its_colour_stays() {
        let old = picture(32, 32, 120, 12);
        let mut new = old.clone();
        paint(&mut new, 16, 0, 16, [120; 3]);
        assert_eq!(changed(&compare(&old, &new).unwrap()), [1]);
        assert_eq!(changed(&compare(&new, &old).unwrap()), [1]);
    }

    #[test]
    fn grain_and_a_little_light_are_no_change() {
        let old = picture(32, 32, 120, 10);
        // the pattern one texel further on and all of it a little brighter
        let mut new = old.clone();
        new.texels.rotate_left(TEXEL);
        for value in &mut new.texels {
            *value += 5;
        }
        assert_eq!(changed(&compare(&old, &new).unwrap()), []);
    }

    #[test]
    fn a_little_less_detail_where_there_is_much_is_no_change() {
        let strong = picture(16, 16, 120, 30);
        let weaker = picture(16, 16, 120, 25);
        assert_eq!(changed(&compare(&strong, &weaker).unwrap()), []);
        let gone = picture(16, 16, 120, 10);
        assert_eq!(changed(&compare(&strong, &gone).unwrap()), [0]);
    }

    #[test]
    fn a_size_no_squares_fill_is_compared_to_its_edge() {
        let old = picture(40, 20, 120, 0);
        let mut new = old.clone();
        // the last eight columns and the last four rows
        paint(&mut new, 36, 16, 4, [250; 3]);
        let look = compare(&old, &new).unwrap();
        assert_eq!((look.across, look.changed.len()), (3, 6));
        assert_eq!(changed(&look), [5]);
    }

    #[test]
    fn pictures_of_two_sizes_are_not_compared() {
        let old = picture(32, 32, 120, 0);
        assert_eq!(compare(&old, &picture(32, 16, 120, 0)), None);
        assert_eq!(compare(&old, &picture(16, 32, 120, 0)), None);
    }

    #[test]
    fn beside_each_other_the_third_shows_what_changed_alone() {
        let old = picture(32, 16, 100, 0);
        let mut new = old.clone();
        paint(&mut new, 16, 0, 16, [200; 3]);
        let look = compare(&old, &new).unwrap();
        let beside = beside(&old, &new, &look);
        assert_eq!((beside.width, beside.height), (96, 16));
        let texel = |x: usize, y: usize| beside.texels[(y * 96 + x) * TEXEL];
        for y in [0, 15] {
            assert_eq!((texel(0, y), texel(31, y)), (100, 100));
            assert_eq!((texel(32, y), texel(63, y)), (100, 200));
            assert_eq!((texel(64, y), texel(95, y)), (25, 200));
        }
    }
}
