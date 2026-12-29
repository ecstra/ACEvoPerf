//! What a run of numbers comes to, the frame rate of a drive and how far two
//! rows of pairs lie apart.

/// The speed of a run of frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speed {
    pub frames: usize,
    /// The frame rate of the frame in the middle of all by length, and over
    /// all of them.
    pub middle: f64,
    pub average: f64,
    /// The frame rate over the slowest hundredth of the frames.
    pub low: f64,
    pub longest_ms: f64,
    /// All of them together, in milliseconds.
    pub took_ms: f64,
}

impl Speed {
    /// The speed of frames of these lengths in milliseconds, none without a
    /// frame.
    pub fn of(ms: impl IntoIterator<Item = f64>) -> Option<Speed> {
        let ms = sorted(ms);
        let longest_ms = *ms.last()?;
        let count = ms.len();
        let slowest = ms.get(count.saturating_mul(99) / 100..).unwrap_or_default();
        let rate = |ms: &[f64]| 1000.0 * amount(ms.len()) / ms.iter().sum::<f64>();
        Some(Speed {
            frames: count,
            middle: 1000.0 / middle(&ms),
            average: rate(&ms),
            low: rate(slowest),
            longest_ms,
            took_ms: ms.iter().sum(),
        })
    }
}

/// The share of the frames that took longer than one of so many a second.
pub fn share_under(rate: f64, ms: &[f64]) -> f64 {
    let limit = 1000.0 / rate;
    amount(ms.iter().filter(|&&ms| ms > limit).count()) / amount(ms.len().max(1))
}

/// How far the second numbers of a row of pairs lie over the first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Apart {
    pub pairs: usize,
    pub mean: f64,
    /// How far off the mean may be by chance, one standard error of it.
    pub give_or_take: f64,
    /// In how many of the pairs the second number is the higher one.
    pub higher: usize,
}

impl Apart {
    /// What these differences come to, none without one.
    pub fn of(differences: &[f64]) -> Option<Apart> {
        let pairs = differences.len();
        if pairs == 0 {
            return None;
        }
        let mean = mean(differences);
        let squares: f64 = differences.iter().map(|one| (one - mean).powi(2)).sum();
        let spread = (squares / amount(pairs.saturating_sub(1).max(1))).sqrt();
        Some(Apart {
            pairs,
            mean,
            give_or_take: spread / amount(pairs).sqrt(),
            higher: differences.iter().filter(|&&one| one > 0.0).count(),
        })
    }
}

/// The mean of some numbers, nought for none.
pub fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / amount(values.len().max(1))
}

pub fn sorted(values: impl IntoIterator<Item = f64>) -> Vec<f64> {
    let mut values: Vec<f64> = values.into_iter().collect();
    values.sort_by(f64::total_cmp);
    values
}

/// The number in the middle of sorted ones, the upper of two, nought for
/// none.
pub fn middle(sorted: &[f64]) -> f64 {
    sorted.get(sorted.len() / 2).copied().unwrap_or_default()
}

#[expect(
    clippy::cast_precision_loss,
    reason = "counts of frames and samples stay far below 2^53, where every whole number is exact"
)]
pub fn amount(count: usize) -> f64 {
    count as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(one: f64, other: f64) -> bool {
        (one - other).abs() < 0.001
    }

    #[test]
    fn the_speed_of_a_drive_is_that_of_its_frames() {
        // 197 frames of 10 ms and three of 60, 40 and 20
        let mut ms = vec![10.0; 197];
        ms.extend([60.0, 40.0, 20.0]);
        let speed = Speed::of(ms).unwrap();
        assert_eq!(speed.frames, 200);
        assert!(close(speed.middle, 100.0), "{speed:?}");
        assert!(close(speed.average, 200.0 / 2.09), "{speed:?}");
        assert!(close(speed.low, 20.0), "{speed:?}");
        assert!(close(speed.longest_ms, 60.0), "{speed:?}");
        assert!(close(speed.took_ms, 2090.0), "{speed:?}");
        assert_eq!(Speed::of([]), None);
    }

    #[test]
    fn a_frame_of_exactly_80_a_second_is_not_under_it() {
        assert!(close(share_under(80.0, &[12.5, 12.5, 12.5, 12.6]), 0.25));
        assert!(close(share_under(80.0, &[]), 0.0));
    }

    #[test]
    fn a_row_of_differences_says_how_sure_its_mean_is() {
        let apart = Apart::of(&[1.0, 2.0, 3.0, -2.0]).unwrap();
        assert_eq!((apart.pairs, apart.higher), (4, 3));
        assert!(close(apart.mean, 1.0), "{apart:?}");
        // a spread of the root of 14 / 3 over four pairs
        assert!(close(apart.give_or_take, 1.0801), "{apart:?}");
        let one = Apart::of(&[2.0]).unwrap();
        assert!(close(one.mean, 2.0) && close(one.give_or_take, 0.0));
        assert_eq!(Apart::of(&[0.0]).unwrap().higher, 0);
        assert_eq!(Apart::of(&[]), None);
    }

    #[test]
    fn the_middle_of_an_even_row_is_the_upper_of_the_two() {
        assert!(close(middle(&sorted([4.0, 1.0, 3.0, 2.0])), 3.0));
        assert!(close(middle(&[]), 0.0));
        assert!(close(mean(&[1.0, 2.0, 6.0]), 3.0));
        assert!(close(mean(&[]), 0.0));
    }
}
