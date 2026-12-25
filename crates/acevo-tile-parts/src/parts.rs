//! How many of a texture's tiles go to the driver at once, by how long it
//! took for those before, and what that came to over a session.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use acevo_hook::tile_placing::{Part, Placed};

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

/// Where so many single tiles in a row take longer than this each, the time
/// is not in the tiles, and more parts only take more of it.
const HOPELESS: Duration = Duration::from_millis(3);
const IN_A_ROW: usize = 4;

/// How many tiles the next part has.
pub fn next(parts: &[Part]) -> usize {
    let Some(last) = parts.last() else {
        return FIRST;
    };
    if gives_up(parts) {
        return usize::MAX;
    }
    let tiles = if last.took < SHORT {
        last.tiles.saturating_mul(2)
    } else if last.took > LONG {
        last.tiles / 2
    } else {
        last.tiles
    };
    tiles.clamp(FEWEST, MOST)
}

/// Whether the rest goes at once after these parts.
fn gives_up(parts: &[Part]) -> bool {
    let slow = |part: &Part| part.tiles <= FEWEST && part.took > HOPELESS;
    parts
        .last_chunk::<IN_A_ROW>()
        .is_some_and(|last| last.iter().all(slow))
}

/// What a session's loading threads placed.
#[derive(Debug, Default)]
pub struct Totals {
    textures: AtomicU64,
    parts: AtomicU64,
    /// The longest part, in microseconds.
    longest: AtomicU64,
    /// Textures whose rest went at once.
    given_up: AtomicU64,
}

impl Totals {
    pub const fn new() -> Totals {
        Totals {
            textures: AtomicU64::new(0),
            parts: AtomicU64::new(0),
            longest: AtomicU64::new(0),
            given_up: AtomicU64::new(0),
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
        if let [before @ .., _] = &placed.parts[..]
            && gives_up(before)
        {
            self.given_up.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        let of = |count: &AtomicU64| count.load(Ordering::Relaxed);
        let textures = of(&self.textures);
        if textures == 0 {
            return "no texture was placed while loading".to_owned();
        }
        format!(
            "{textures} textures were placed in {} parts, the longest in {:.2} ms, and the rest of {} went at once since small parts were no quicker",
            of(&self.parts),
            Duration::from_micros(of(&self.longest)).as_secs_f64() * 1_000.0,
            of(&self.given_up)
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
    fn small_parts_that_do_not_help_are_given_up() {
        for (before, over) in [
            (&[part(1, 3_001); 4][..], true),
            (
                &[
                    part(2, 9_000),
                    part(1, 9_000),
                    part(1, 9_000),
                    part(1, 9_000),
                    part(1, 9_000),
                ],
                true,
            ),
            // a few may have waited for the frame's own call
            (
                &[
                    part(2, 9_000),
                    part(1, 9_000),
                    part(1, 9_000),
                    part(1, 9_000),
                ],
                false,
            ),
            (
                &[part(1, 9_000), part(1, 9_000), part(1, 9_000), part(1, 400)],
                false,
            ),
            (
                &[part(1, 400), part(1, 9_000), part(1, 9_000), part(1, 9_000)],
                false,
            ),
            (&[part(1, 3_000); 4], false),
            (&[part(2, 9_000); 4], false),
        ] {
            assert_eq!(next(before) == usize::MAX, over, "{before:?}");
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
        // 30 microseconds a call and 2 a tile, as measured on the owner's card outside of the game, and as many tiles as the largest texture there has with all its levels
        let quick = placed(340, 30, 2);
        assert!(quick.parts.iter().all(|part| part.took < LONG), "{quick:?}");
        assert!(quick.parts.len() <= 8, "{quick:?}");
    }

    #[test]
    fn the_ground_holds_the_driver_for_one_tile_at_a_time() {
        // the ground's 81 tiles took up to 123 ms at once in the owner's drive
        let ground = placed(81, 30, 1_500);
        assert_eq!(ground.parts[0].took, Duration::from_micros(3_030));
        assert!(ground.parts[1..].iter().all(|part| part.tiles == 1));
        assert_eq!(ground.parts.len(), 80);
    }

    #[test]
    fn a_call_that_is_slow_whatever_it_holds_is_made_five_times_more_at_most() {
        let placed = placed(1_024, 30_000, 2);
        let tiles: Vec<_> = placed.parts.iter().map(|part| part.tiles).collect();
        assert_eq!(tiles, [2, 1, 1, 1, 1, 1_018]);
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
            "3 textures were placed in 17 parts, the longest in 32.04 ms, and the rest of 1 went at once since small parts were no quicker"
        );
    }
}
