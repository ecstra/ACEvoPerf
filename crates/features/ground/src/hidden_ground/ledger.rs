//! What is known of the ground's tiles so far, kept on the game's thread.

use std::collections::HashMap;

use crate::shared::heights::Range;
use crate::shared::tiles::Tile;

/// The height of the box the game gives a tile whose scale is one, in
/// metres.
const BOX_METRES: f32 = 1000.0;

/// What the box is made wider by at the bottom and at the top, in metres.
const SPARE: f32 = 1.0;

/// The game keeps the scale with 11 digits of precision, which may take this
/// share off it.
const ROUNDING: f32 = 1.001;

/// What the measuring thread has to tell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// The range of a tile, none where its square has no ground.
    Measured(Tile, Option<Range>),
    /// Something is wrong with the files, so no range is trusted any more.
    Stopped,
}

/// The tiles asked about and what came back.
#[derive(Debug, Default)]
pub struct Ledger {
    /// None for a tile still being measured and for one with no range.
    tiles: HashMap<Tile, Option<Range>>,
    stopped: bool,
}

impl Ledger {
    pub fn hear(&mut self, news: News) {
        match news {
            News::Measured(tile, range) => {
                self.tiles.insert(tile, range);
            }
            News::Stopped => self.stopped = true,
        }
    }

    /// The tile's range, where it is known. `ask` is called for a tile not
    /// met before and answers whether the question went through, so one that
    /// did not is asked again the next time.
    pub fn range(&mut self, tile: Tile, ask: impl FnOnce(Tile) -> bool) -> Option<Range> {
        if self.stopped {
            return None;
        }
        if let Some(&known) = self.tiles.get(&tile) {
            return known;
        }
        if ask(tile) {
            self.tiles.insert(tile, None);
        }
        None
    }
}

/// The box a tile with this range is culled by, its lowest point in metres
/// and its height as the scale the game takes.
pub fn culling_box(range: Range) -> (f32, f32) {
    let lowest = range.low - SPARE;
    let highest = range.high + SPARE;
    (lowest, (highest - lowest) * ROUNDING / BOX_METRES)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RANGE: Range = Range {
        low: 300.0,
        high: 420.0,
    };

    fn tile(x: f32) -> Tile {
        Tile::at(x, 0.0, 0).unwrap()
    }

    #[test]
    fn a_new_tile_is_asked_about_once_and_known_once_it_was_measured() {
        let mut ledger = Ledger::default();
        let mut asked = Vec::new();
        let mut look = |ledger: &mut Ledger, x| {
            ledger.range(tile(x), |tile| {
                asked.push(tile);
                true
            })
        };
        assert_eq!(look(&mut ledger, 0.0), None);
        assert_eq!(look(&mut ledger, 32.0), None);
        assert_eq!(look(&mut ledger, 0.0), None);
        ledger.hear(News::Measured(tile(0.0), Some(RANGE)));
        ledger.hear(News::Measured(tile(32.0), None));
        assert_eq!(look(&mut ledger, 0.0), Some(RANGE));
        assert_eq!(look(&mut ledger, 32.0), None);
        assert_eq!(asked, [tile(0.0), tile(32.0)]);
    }

    #[test]
    fn a_question_that_did_not_go_through_is_asked_again() {
        let mut ledger = Ledger::default();
        let mut times = 0;
        for goes_through in [false, false, true, true] {
            let range = ledger.range(tile(0.0), |_| {
                times += 1;
                goes_through
            });
            assert_eq!(range, None);
        }
        assert_eq!(times, 3);
    }

    #[test]
    fn once_the_files_are_not_trusted_no_tile_has_a_range_or_is_asked_about() {
        let mut ledger = Ledger::default();
        ledger.hear(News::Measured(tile(0.0), Some(RANGE)));
        ledger.hear(News::Stopped);
        for x in [0.0, 32.0] {
            assert_eq!(ledger.range(tile(x), |_| panic!("asked")), None);
        }
    }

    #[test]
    fn the_box_holds_the_ground_with_a_metre_to_spare() {
        for range in [
            RANGE,
            Range {
                low: 500.0,
                high: 500.0,
            },
            Range {
                low: 0.0,
                high: 1024.0,
            },
        ] {
            let (lowest, height) = culling_box(range);
            assert_eq!(lowest, range.low - 1.0);
            // what is left of the scale once the game cut it to 11 digits
            let kept = height * (1.0 - 1.0 / 1024.0);
            let top = lowest + kept * 1000.0;
            assert!(top >= range.high + 0.99, "{range:?} ends at {top}");
            assert!(top < range.high + 3.0, "{range:?} ends at {top}");
        }
    }
}
