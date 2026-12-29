//! Which piece lies where in which block. A block is a buffer of 4 MB, and a
//! piece takes as much of it as its data needs, in steps of 256 bytes. A new
//! piece goes into the smallest hole it fits in, so the large ones stay for
//! large pieces.

use std::collections::BTreeMap;

use acevo_hook::model_pieces::{Found, Home, Place};

/// How long a block is.
const BLOCK_BYTES: u32 = 4 << 20;

/// The largest piece that shares. A larger one loses little to its last slot.
const LARGEST: u64 = 256 << 10;

/// The step pieces start at, the widest any use of a buffer asks for.
const STEP: u64 = 256;

/// The slot Direct3D gives a buffer of its own, whole.
const SLOT: u64 = 64 << 10;

/// One block, by the handle the game's side knows it by.
struct Block<B> {
    home: Home,
    handle: B,
    /// The free stretches, each by its start, no two of them side by side.
    holes: BTreeMap<u32, u32>,
    /// The bytes of each piece's data, by its start.
    pieces: BTreeMap<u32, u64>,
}

/// What the pieces take and save at one time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shared {
    pieces: u64,
    blocks: u64,
    /// What as many buffers of their own would take beyond the blocks.
    saved: i64,
}

impl Shared {
    /// The line for the end of the log.
    pub(crate) fn summary(self) -> String {
        if self.pieces == 0 {
            return "no small pieces of models shared their memory".to_owned();
        }
        format!(
            "at the best moment {} small pieces of models shared {} blocks of {} MB, which took {} MB less than a buffer for each",
            self.pieces,
            self.blocks,
            BLOCK_BYTES >> 20,
            self.saved >> 20
        )
    }
}

/// The room a piece of `bytes` takes in a block, where it shares at all.
fn room(bytes: u64) -> Option<u32> {
    if !(1..=LARGEST).contains(&bytes) {
        return None;
    }
    u32::try_from(bytes.next_multiple_of(STEP)).ok()
}

/// What a buffer of its own would take for a piece of `bytes`.
fn slots(bytes: u64) -> i64 {
    i64::try_from(bytes.next_multiple_of(SLOT)).unwrap_or(i64::MAX)
}

impl<B> Block<B> {
    /// Puts a piece at the start of the hole at `at`.
    fn take(&mut self, at: u32, room: u32, bytes: u64) -> Option<()> {
        let left = self.holes.get(&at)?.checked_sub(room)?;
        self.holes.remove(&at);
        if left > 0 {
            self.holes.insert(at.checked_add(room)?, left);
        }
        self.pieces.insert(at, bytes);
        Some(())
    }

    /// Makes a hole of the piece at `at`, joined with the ones beside it.
    /// Answers the bytes it held.
    fn free(&mut self, at: u32) -> Option<u64> {
        let bytes = self.pieces.remove(&at)?;
        let mut start = at;
        let mut length = room(bytes)?;
        if let Some(behind) = self.holes.remove(&at.checked_add(length)?) {
            length = length.checked_add(behind)?;
        }
        let before = self.holes.range(..at).next_back();
        let before = before.map(|(&hole, &long)| (hole, long));
        if let Some((hole, long)) = before
            && hole.checked_add(long) == Some(at)
        {
            start = hole;
            length = length.checked_add(long)?;
        }
        self.holes.insert(start, length);
        Some(bytes)
    }
}

/// Every block and the pieces in it.
pub(crate) struct Places<B> {
    blocks: Vec<Block<B>>,
    now: Shared,
    most: Shared,
}

impl<B: Copy> Places<B> {
    pub(crate) const fn new() -> Places<B> {
        let none = Shared {
            pieces: 0,
            blocks: 0,
            saved: 0,
        };
        Places {
            blocks: Vec::new(),
            now: none,
            most: none,
        }
    }

    /// A place for a piece of `bytes`, taken for it.
    pub(crate) fn find(&mut self, home: Home, bytes: u64) -> Found<B> {
        let Some(room) = room(bytes) else {
            return Found::Own;
        };
        let holes = |(number, block): (usize, &Block<B>)| {
            let fits = block.holes.iter().filter(|&(_, &long)| long >= room);
            let smallest = fits.map(|(&at, &long)| (long, at)).min();
            smallest.map(|(long, at)| (long, number, at))
        };
        let blocks = self.blocks.iter().enumerate();
        let smallest = blocks
            .filter(|(_, block)| block.home == home)
            .filter_map(holes)
            .min();
        smallest
            .and_then(|(_, number, at)| self.take(number, at, room, bytes))
            .map_or(
                Found::NoRoom {
                    block_bytes: u64::from(BLOCK_BYTES),
                },
                Found::Place,
            )
    }

    /// Takes in a new block and a place in it for the piece it was made for.
    pub(crate) fn add(&mut self, home: Home, bytes: u64, handle: B) -> Option<Place<B>> {
        let room = room(bytes)?;
        self.blocks.push(Block {
            home,
            handle,
            holes: BTreeMap::from([(0, BLOCK_BYTES)]),
            pieces: BTreeMap::new(),
        });
        self.now.blocks += 1;
        self.now.saved -= i64::from(BLOCK_BYTES);
        self.take(self.blocks.len().checked_sub(1)?, 0, room, bytes)
    }

    fn take(&mut self, number: usize, at: u32, room: u32, bytes: u64) -> Option<Place<B>> {
        let block = self.blocks.get_mut(number)?;
        block.take(at, room, bytes)?;
        self.now.pieces += 1;
        self.now.saved += slots(bytes);
        if self.most.pieces == 0 || self.now.saved > self.most.saved {
            self.most = self.now;
        }
        Some(Place {
            block: block.handle,
            at,
        })
    }

    /// The piece at `at` in the block that `is` it has gone. Answers the
    /// block where that was its last piece, which leaves with it.
    pub(crate) fn gone(&mut self, is: impl Fn(&B) -> bool, at: u32) -> Option<B> {
        let number = self.blocks.iter().position(|block| is(&block.handle))?;
        let block = self.blocks.get_mut(number)?;
        let bytes = block.free(at)?;
        self.now.pieces -= 1;
        self.now.saved -= slots(bytes);
        if !block.pieces.is_empty() {
            return None;
        }
        self.now.blocks -= 1;
        self.now.saved += i64::from(BLOCK_BYTES);
        Some(self.blocks.swap_remove(number).handle)
    }

    /// What was shared at the time it saved the most.
    pub(crate) fn most(&self) -> Shared {
        self.most
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Home = Home {
        renderer: 0x1000,
        kind: 26,
        written: false,
    };

    /// Puts a piece into the blocks, a new one numbered `block` where none
    /// has room.
    fn put(places: &mut Places<u32>, bytes: u64, block: u32) -> Place<u32> {
        match places.find(HOME, bytes) {
            Found::Place(place) => place,
            Found::NoRoom { block_bytes } => {
                assert_eq!(block_bytes, u64::from(BLOCK_BYTES));
                places.add(HOME, bytes, block).unwrap()
            }
            Found::Own => panic!("{bytes} bytes share"),
        }
    }

    fn at(block: u32, at: u32) -> Place<u32> {
        Place { block, at }
    }

    #[test]
    fn pieces_lie_one_behind_the_other_in_steps_of_256_bytes() {
        let mut places = Places::new();
        assert_eq!(put(&mut places, 1, 7), at(7, 0));
        assert_eq!(put(&mut places, 256, 8), at(7, 256));
        assert_eq!(put(&mut places, 257, 8), at(7, 512));
        assert_eq!(put(&mut places, 10, 8), at(7, 1_024));
    }

    #[test]
    fn a_piece_shares_up_to_256_kb_and_a_block_holds_16_of_those() {
        let mut places = Places::new();
        for piece in 0..16 {
            assert_eq!(put(&mut places, 256 << 10, 1), at(1, piece * (256 << 10)));
        }
        assert_eq!(put(&mut places, 256 << 10, 2), at(2, 0));
        for bytes in [0, (256 << 10) + 1, u64::MAX] {
            assert_eq!(places.find(HOME, bytes), Found::Own, "{bytes} bytes");
            assert_eq!(places.add(HOME, bytes, 3), None, "{bytes} bytes");
        }
    }

    #[test]
    fn a_new_piece_takes_the_smallest_hole_it_fits_in() {
        let mut places = Places::new();
        for bytes in [4_096, 256, 1_024, 256, 2_048, 256] {
            put(&mut places, bytes, 1);
        }
        // three holes, of 4,096, 1,024 and 2,048 bytes, and the end
        for hole in [0, 4_352, 5_632] {
            assert_eq!(places.gone(|&block| block == 1, hole), None);
        }
        assert_eq!(put(&mut places, 1_500, 2), at(1, 5_632));
        assert_eq!(put(&mut places, 900, 2), at(1, 4_352));
        assert_eq!(put(&mut places, 512, 2), at(1, 5_632 + 1_536));
        assert_eq!(put(&mut places, 3_000, 2), at(1, 0));
    }

    #[test]
    fn holes_side_by_side_join_whichever_goes_first() {
        for order in [[0, 1, 2], [2, 1, 0], [0, 2, 1], [1, 0, 2]] {
            let mut places = Places::new();
            for _ in 0..4 {
                put(&mut places, 1_000, 1);
            }
            for piece in order {
                assert_eq!(places.gone(|&block| block == 1, piece * 1_024), None);
            }
            // the three make one hole, smaller than the block's end
            assert_eq!(put(&mut places, 3_072, 2), at(1, 0), "{order:?}");
        }
    }

    #[test]
    fn pieces_of_another_renderer_or_kind_get_a_block_of_their_own() {
        let mut places = Places::new();
        put(&mut places, 100, 1);
        let no_room = Found::NoRoom {
            block_bytes: u64::from(BLOCK_BYTES),
        };
        for home in [
            Home {
                renderer: 0x2000,
                ..HOME
            },
            Home { kind: 27, ..HOME },
            Home {
                written: true,
                ..HOME
            },
        ] {
            assert_eq!(places.find(home, 100), no_room, "{home:?}");
        }
    }

    #[test]
    fn a_block_leaves_with_its_last_piece_and_only_once() {
        let mut places = Places::new();
        put(&mut places, 100, 1);
        put(&mut places, 100, 1);
        assert_eq!(places.gone(|&block| block == 1, 0), None);
        // nothing lies there any more, nor in a block it does not know
        assert_eq!(places.gone(|&block| block == 1, 0), None);
        assert_eq!(places.gone(|&block| block == 9, 256), None);
        assert_eq!(places.gone(|&block| block == 1, 256), Some(1));
        assert_eq!(places.gone(|&block| block == 1, 256), None);
        assert_eq!(put(&mut places, 100, 2), at(2, 0));
    }

    #[test]
    fn what_was_saved_the_most_stays_after_the_pieces_are_gone() {
        let mut places = Places::new();
        assert_eq!(places.most(), Shared::default());
        // 100 pieces of 70,000 bytes would take two slots each, and 59 fit in a block
        let taken: Vec<_> = (0..100)
            .map(|piece| put(&mut places, 70_000, 1 + piece / 59))
            .collect();
        let most = Shared {
            pieces: 100,
            blocks: 2,
            saved: 100 * 2 * 65_536 - 2 * 4 * 1_048_576,
        };
        assert_eq!(most.saved, 4_718_592);
        assert_eq!(places.now, most);
        for place in taken {
            places.gone(|&block| block == place.block, place.at);
        }
        assert_eq!(places.most(), most);
        assert_eq!(places.now, Shared::default());
    }

    #[test]
    fn the_first_of_two_equal_moments_is_the_one_kept() {
        let mut places = Places::new();
        // one piece of two slots saves as much as two pieces of one
        let place = put(&mut places, 70_000, 1);
        let one = Shared {
            pieces: 1,
            blocks: 1,
            saved: 2 * 65_536 - 4 * 1_048_576,
        };
        assert_eq!(places.most(), one);
        assert_eq!(places.gone(|&block| block == 1, place.at), Some(1));
        put(&mut places, 100, 2);
        put(&mut places, 100, 2);
        let two = Shared { pieces: 2, ..one };
        assert_eq!(places.now, two);
        assert_eq!(places.most(), one);
    }

    #[test]
    fn the_summary_names_the_pieces_the_blocks_and_what_they_saved() {
        let none = Shared::default().summary();
        assert_eq!(none, "no small pieces of models shared their memory");
        let shared = Shared {
            pieces: 5_555,
            blocks: 45,
            saved: 252 << 20,
        };
        assert_eq!(
            shared.summary(),
            "at the best moment 5555 small pieces of models shared 45 blocks of 4 MB, which took 252 MB less than a buffer for each"
        );
    }

    #[test]
    fn no_two_pieces_ever_lie_over_each_other() {
        let mut places = Places::new();
        let mut live: Vec<(Place<u32>, u64)> = Vec::new();
        let mut seed = 1_u64;
        let mut random = |below: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % below
        };
        let mut blocks = 0;
        for step in 0..6_000 {
            if step > 1_500 && random(2) == 0 {
                let gone = usize::try_from(random(u64::try_from(live.len()).unwrap())).unwrap();
                let (place, _) = live.swap_remove(gone);
                let left = places.gone(|&block| block == place.block, place.at);
                let last = !live.iter().any(|(other, _)| other.block == place.block);
                assert_eq!(left, last.then_some(place.block));
            } else {
                let largest = if random(4) == 0 { LARGEST } else { 9_000 };
                let bytes = 1 + random(largest);
                blocks += 1;
                live.push((put(&mut places, bytes, blocks), bytes));
            }
        }
        live.sort_unstable_by_key(|(place, _)| (place.block, place.at));
        for pair in live.windows(2) {
            let [(first, bytes), (second, _)] = pair else {
                unreachable!("two at a time")
            };
            let end = u64::from(first.at) + bytes;
            assert!(first.block != second.block || end <= u64::from(second.at));
        }
        for (place, bytes) in &live {
            assert_eq!(place.at % 256, 0);
            assert!(u64::from(place.at) + bytes <= u64::from(BLOCK_BYTES));
        }
        // pieces and holes fill each block exactly, and no hole is empty
        for block in &places.blocks {
            let rooms = block.pieces.values().filter_map(|&bytes| room(bytes));
            let holes = block.holes.values().copied();
            assert!(block.holes.values().all(|&long| long > 0));
            assert_eq!(rooms.chain(holes).sum::<u32>(), BLOCK_BYTES);
        }
        // the blocks stay well filled
        let held: u64 = live.iter().map(|(_, bytes)| bytes).sum();
        let taken = places.now.blocks * u64::from(BLOCK_BYTES);
        assert_eq!(places.now.pieces, u64::try_from(live.len()).unwrap());
        assert!(
            taken < held + held / 5 + u64::from(BLOCK_BYTES),
            "{taken} for {held}"
        );
    }
}
