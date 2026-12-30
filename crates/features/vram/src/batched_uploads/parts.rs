//! How many of a texture's tiles go to the driver at once, by how long it
//! took for those before, and what that came to over a session.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::hook::{Part, Placed};

/// The tiles of a texture's first part. A tile that held another kind of
/// texture before takes the driver up to a millisecond and a half, so the
/// first part has next to none, and a texture without such tiles is soon at
/// many.
const FIRST: usize = 2;

/// The fewest and the most a part has.
const FEWEST: usize = 1;
const MOST: usize = 1_024;

/// A part that took less makes the next one twice as large, and one that
/// took more half as large.
const SHORT: Duration = Duration::from_micros(250);
const LONG: Duration = Duration::from_micros(500);

/// Where so many single tiles in a row take longer than this each, a part of
/// two is tried. A call may take that long whatever it holds, or each tile in
/// it does.
const SLOW: Duration = Duration::from_millis(3);
const IN_A_ROW: usize = 4;

/// How many tiles the next part has.
pub fn next(parts: &[Part]) -> usize {
    let Some(last) = parts.last() else {
        return FIRST;
    };
    let tiles = if let Some(tiles) = tried(parts) {
        tiles
    } else if last.took < SHORT {
        last.tiles.saturating_mul(2)
    } else if last.took > LONG {
        last.tiles / 2
    } else {
        last.tiles
    };
    tiles.clamp(FEWEST, MOST)
}

/// How many tiles are tried next where all is slow. A part of twice as many
/// tiles tells where the time goes. Where it takes hardly longer the calls
/// themselves are slow, so fewer and larger ones are quicker and it goes on
/// growing. Where it does take longer the tiles are, so it is one at a time
/// again, since a frame waits for a whole part.
fn tried(parts: &[Part]) -> Option<usize> {
    if let [.., before, last] = parts
        && last.took > SLOW
        && last.tiles == before.tiles.saturating_mul(2)
    {
        let hardly_longer = last.took.saturating_mul(2) < before.took.saturating_mul(3);
        return Some(if hardly_longer {
            last.tiles.saturating_mul(2)
        } else {
            FEWEST
        });
    }
    let slow = |part: &Part| part.tiles <= FEWEST && part.took > SLOW;
    let last = parts.last_chunk::<IN_A_ROW>()?;
    last.iter().all(slow).then_some(FIRST)
}

/// What a session's loading threads placed.
#[derive(Debug, Default)]
pub struct Totals {
    textures: AtomicU64,
    parts: AtomicU64,
    /// The longest part, in microseconds.
    longest: AtomicU64,
}

impl Totals {
    pub const fn new() -> Totals {
        Totals {
            textures: AtomicU64::new(0),
            parts: AtomicU64::new(0),
            longest: AtomicU64::new(0),
        }
    }

    /// A texture is placed.
    pub fn done(&self, placed: &Placed) {
        let parts = u64::try_from(placed.parts.len()).unwrap_or(u64::MAX);
        self.textures.fetch_add(1, Ordering::Relaxed);
        self.parts.fetch_add(parts, Ordering::Relaxed);
        let longest = placed.parts.iter().map(|part| part.took).max();
        let longest = longest.map_or(0, |took| took.as_micros());
        self.longest.fetch_max(
            u64::try_from(longest).unwrap_or(u64::MAX),
            Ordering::Relaxed,
        );
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        let of = |count: &AtomicU64| count.load(Ordering::Relaxed);
        let textures = of(&self.textures);
        if textures == 0 {
            return "no texture was placed while loading".to_owned();
        }
        format!(
            "{textures} textures were placed in {} parts, the longest in {:.2} ms",
            of(&self.parts),
            Duration::from_micros(of(&self.longest)).as_secs_f64() * 1_000.0
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(tiles: usize, micros: u64) -> Part {
        Part {
            tiles,
            took: Duration::from_micros(micros),
        }
    }

    #[test]
    fn a_part_goes_by_how_long_the_one_before_took() {
        for (before, tiles) in [
            (&[][..], 2),
            // quick ones grow, slow ones shrink and those between stay
            (&[part(8, 249)], 16),
            (&[part(8, 250)], 8),
            (&[part(8, 500)], 8),
            (&[part(8, 501)], 4),
            (&[part(2, 100), part(4, 100)], 8),
            (&[part(2, 100), part(4, 900)], 2),
            // within 1 and 1,024
            (&[part(1, 900)], 1),
            (&[part(3, 900)], 1),
            (&[part(1_024, 100)], 1_024),
            (&[part(700, 100)], 1_024),
        ] {
            assert_eq!(next(before), tiles, "{before:?}");
        }
    }

    #[test]
    fn a_part_of_two_is_tried_after_four_slow_tiles() {
        for (before, tiles) in [
            (&[part(1, 3_001); 4][..], 2),
            (
                &[
                    part(2, 9_000),
                    part(1, 9_000),
                    part(1, 9_000),
                    part(1, 9_000),
                    part(1, 9_000),
                ],
                2,
            ),
            // a few may have waited for the frame's own call
            (
                &[
                    part(2, 9_000),
                    part(1, 9_000),
                    part(1, 9_000),
                    part(1, 9_000),
                ],
                1,
            ),
            (
                &[part(1, 9_000), part(1, 9_000), part(1, 9_000), part(1, 400)],
                1,
            ),
            (
                &[part(1, 400), part(1, 9_000), part(1, 9_000), part(1, 9_000)],
                1,
            ),
            (&[part(1, 3_000); 4], 1),
            (&[part(2, 9_000); 4], 1),
        ] {
            assert_eq!(next(before), tiles, "{before:?}");
        }
    }

    #[test]
    fn a_larger_part_tells_whether_the_calls_are_slow_or_the_tiles() {
        for (before, tiles) in [
            // hardly longer, so it grows
            (&[part(1, 4_000), part(2, 4_000)][..], 4),
            (&[part(1, 4_000), part(2, 5_999)], 4),
            (&[part(512, 30_000), part(1_024, 30_100)], 1_024),
            // half as long again and more, so it is one at a time
            (&[part(1, 4_000), part(2, 6_000)], 1),
            (&[part(1, 4_000), part(2, 8_000)], 1),
            (&[part(8, 4_000), part(16, 8_000)], 1),
            // one that is not slow goes by its time alone
            (&[part(1, 4_000), part(2, 3_000)], 1),
            (&[part(2, 100), part(4, 3_000)], 2),
            // and a smaller one tells nothing
            (&[part(8, 9_000), part(4, 9_000)], 2),
        ] {
            assert_eq!(next(before), tiles, "{before:?}");
        }
    }

    /// The parts of a texture of so many tiles, where each call takes so
    /// long and each tile so long more, in microseconds.
    fn placed(tiles: usize, call: u64, tile: u64) -> Placed {
        let mut parts = Vec::new();
        let mut left = tiles;
        while left > 0 {
            let now = next(&parts).min(left);
            assert!(now > 0, "a part of nothing");
            parts.push(part(now, call + tile * u64::try_from(now).unwrap()));
            left -= now;
        }
        Placed {
            tiles,
            stretches: tiles,
            regions: 1,
            parts,
        }
    }

    #[test]
    fn a_texture_holds_the_driver_for_half_a_millisecond_at_a_time() {
        // 30 microseconds a call and 2 a tile, as measured on one card outside of the game, and as many tiles as the largest texture there has with all its levels
        let quick = placed(340, 30, 2);
        assert!(quick.parts.iter().all(|part| part.took < LONG), "{quick:?}");
        assert!(quick.parts.len() <= 8, "{quick:?}");
    }

    #[test]
    fn the_ground_holds_the_driver_for_one_tile_at_a_time() {
        // the ground's 81 tiles took up to 123 ms at once in a measured drive
        let ground = placed(81, 30, 1_500);
        assert_eq!(ground.parts[0].took, Duration::from_micros(3_030));
        assert!(ground.parts[1..].iter().all(|part| part.tiles == 1));
        assert_eq!(ground.parts.len(), 80);
    }

    #[test]
    fn a_call_that_is_slow_whatever_it_holds_is_made_a_few_times() {
        let placed = placed(1_024, 30_000, 2);
        let tiles: Vec<_> = placed.parts.iter().map(|part| part.tiles).collect();
        assert_eq!(tiles, [2, 1, 1, 1, 1, 2, 4, 8, 16, 32, 64, 128, 256, 508]);
    }

    #[test]
    fn slow_tiles_never_go_many_at_once() {
        // a windshield's 256 tiles took 2 to 5 ms each online, and the last 224 at once 213 ms
        let slow = placed(256, 40, 3_500);
        let longest = slow.parts.iter().map(|part| part.took).max().unwrap();
        assert_eq!(longest, Duration::from_micros(7_040));
        let at_once = slow.parts.iter().filter(|part| part.tiles > 1).count();
        assert!(at_once <= slow.parts.len() / 5 + 1, "{at_once}");
    }

    #[test]
    fn the_summary_says_how_the_textures_went() {
        let totals = Totals::new();
        assert_eq!(totals.summary(), "no texture was placed while loading");
        totals.done(&placed(340, 30, 2));
        totals.done(&placed(10, 30, 2));
        totals.done(&placed(1_024, 30_000, 2));
        assert_eq!(
            totals.summary(),
            "3 textures were placed in 25 parts, the longest in 31.02 ms"
        );
    }
}
