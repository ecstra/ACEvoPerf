//! The squares of the ground the game asks about, read from its own objects
//! once and looked at again once a frame, since it asks several hundred
//! times in each.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use acevo_sys::game::layout;

use super::card::Heights;
use crate::gpu_timer::com;
use crate::process::{read_pointer, read_words};

/// What the game asks about a tile whose level it has not loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Missing {
    pub(super) level: u8,
    /// The finest level loaded, counted as the tile's, or past every level
    /// where nothing is.
    pub(super) loaded: u8,
    /// The answer the game wants to hear before it draws the tile.
    pub(super) wanted: i32,
}

/// A square's heights as the game has them.
#[derive(Debug)]
pub(super) struct Square {
    pub(super) heights: Heights,
    /// The number of the finest level, counted the game's way, from the
    /// coarsest on.
    finest: i32,
}

impl Square {
    /// Reads the game's `texture`, where it is a square's heights.
    fn read(texture: usize) -> Option<Square> {
        let resource = resource_of(texture)?;
        let heights = com::plausible(resource.as_ptr())
            .then(|| Heights::hold(resource))
            .flatten()?;
        let [start, end] = read_words(texture.checked_add(layout::TEXTURE_LEVELS)?)?;
        let bytes = usize::try_from(end.checked_sub(start)?).ok()?;
        let levels = i32::try_from(bytes.checked_div(layout::LEVEL_BYTES)?).ok()?;
        let finest = levels.checked_sub(1).filter(|&finest| finest >= 0)?;
        Some(Square { heights, finest })
    }

    /// What there is to ask about a tile of `level` where the game's own
    /// answer is `own`, nothing where that will do.
    pub(super) fn missing(&self, own: i32, level: u32) -> Option<Missing> {
        let level = u8::try_from(level).ok()?;
        let wanted = (self.finest - i32::from(level)).max(0);
        if own >= wanted {
            return None;
        }
        // the game answers -1 before the first level
        let loaded = if own < 0 {
            u8::MAX
        } else {
            u8::try_from(self.finest - own).ok()?
        };
        Some(Missing {
            level,
            loaded,
            wanted,
        })
    }
}

/// Where the card's own texture behind the game's should be.
fn resource_of(texture: usize) -> Option<NonNull<c_void>> {
    let memory = read_pointer(texture.checked_add(layout::TEXTURE_MEMORY)?)?;
    let resource = read_pointer(memory.checked_add(layout::MEMORY_RESOURCE)?)?;
    NonNull::new(ptr::with_exposed_provenance_mut(resource))
}

/// One of the game's textures and what it was read as.
struct Known {
    texture: usize,
    square: Option<Square>,
    /// Whether it was looked at in this frame.
    fresh: bool,
}

/// The squares asked about in this frame and the one before.
pub(super) struct Squares {
    known: Vec<Known>,
}

impl Squares {
    pub(super) const fn new() -> Squares {
        Squares { known: Vec::new() }
    }

    /// The square whose heights the game's `texture` holds.
    pub(super) fn of(&mut self, texture: usize) -> Option<&Square> {
        let at = self.known.iter().position(|known| known.texture == texture);
        let at = at.unwrap_or_else(|| {
            self.known.push(Known {
                texture,
                square: None,
                fresh: false,
            });
            self.known.len() - 1
        });
        let known = self.known.get_mut(at)?;
        if !known.fresh {
            known.fresh = true;
            let same = known
                .square
                .as_ref()
                .is_some_and(|square| square.heights.are_at(resource_of(texture)));
            if !same {
                known.square = Square::read(texture);
            }
        }
        known.square.as_ref()
    }

    /// Lets go of the squares nobody asked about in this frame.
    pub(super) fn end_frame(&mut self) {
        self.known.retain(|known| known.fresh);
        for known in &mut self.known {
            known.fresh = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use acevo_sys::d3d12::DXGI_FORMAT_R32_FLOAT;

    use super::super::card::tests::{Bench, references_to as references};
    use super::*;
    use crate::gpu_timer::com::Owned;

    /// A texture of the game's with five levels, laid out as the game has it
    /// around the card's texture given.
    struct Laid {
        texture: Vec<u8>,
        memory: Vec<u8>,
    }

    impl Laid {
        fn around(resource: &Owned) -> Laid {
            let mut laid = Laid {
                texture: vec![0; 0x200],
                memory: vec![0; 0x20],
            };
            laid.point_to(resource);
            let memory = laid.memory.as_ptr().expose_provenance();
            put(&mut laid.texture, layout::TEXTURE_MEMORY, memory);
            put(&mut laid.texture, layout::TEXTURE_LEVELS, 0x5000);
            put(&mut laid.texture, layout::TEXTURE_LEVELS + 8, 0x50F0);
            laid
        }

        fn point_to(&mut self, resource: &Owned) {
            let address = resource.as_ptr().expose_provenance();
            put(&mut self.memory, layout::MEMORY_RESOURCE, address);
        }

        fn address(&self) -> usize {
            self.texture.as_ptr().expose_provenance()
        }
    }

    fn put(buffer: &mut [u8], at: usize, word: usize) {
        buffer[at..at + 8].copy_from_slice(&word.to_le_bytes());
    }

    #[test]
    fn the_game_is_asked_for_the_level_a_tile_needs() {
        let bench = Bench::new();
        let resource = bench.texture(|_| {});
        let laid = Laid::around(&resource);
        let square = Square::read(laid.address()).unwrap();
        // the game's own answer, the tile's level, what is missing
        for (own, level, missing) in [
            (4, 0, None),
            (3, 0, Some((1, 4))),
            (2, 0, Some((2, 4))),
            (2, 1, Some((2, 3))),
            (2, 2, None),
            (3, 1, None),
            (0, 3, Some((4, 1))),
            (0, 4, None),
            (0, 6, None),
            (-1, 6, Some((255, 0))),
            (-1, 0, Some((255, 4))),
        ] {
            let expected = missing.map(|(loaded, wanted)| Missing {
                level: u8::try_from(level).unwrap(),
                loaded,
                wanted,
            });
            assert_eq!(square.missing(own, level), expected, "{own} {level}");
        }
        assert_eq!(square.missing(0, 256), None);
    }

    #[test]
    fn a_texture_that_is_no_square_s_heights_gives_nothing() {
        let bench = Bench::new();
        let mut squares = Squares::new();
        assert!(squares.of(0x1000).is_none());

        let floats = bench.texture(|desc| desc.format = DXGI_FORMAT_R32_FLOAT);
        let other = Laid::around(&floats);
        assert!(squares.of(other.address()).is_none());

        let good = bench.texture(|_| {});
        let mut no_levels = Laid::around(&good);
        put(&mut no_levels.texture, layout::TEXTURE_LEVELS + 8, 0x5000);
        assert!(squares.of(no_levels.address()).is_none());
        let mut backwards = Laid::around(&good);
        put(&mut backwards.texture, layout::TEXTURE_LEVELS + 8, 0x4000);
        assert!(squares.of(backwards.address()).is_none());

        let mut nothing = Laid::around(&good);
        put(&mut nothing.memory, layout::MEMORY_RESOURCE, 0);
        assert!(squares.of(nothing.address()).is_none());
        assert!(squares.of(Laid::around(&good).address()).is_some());
    }

    #[test]
    fn a_square_is_held_while_the_game_asks_about_it() {
        let bench = Bench::new();
        let resource = bench.texture(|_| {});
        let laid = Laid::around(&resource);
        let mut squares = Squares::new();
        let alone = references(resource.as_ptr());
        for _ in 0..3 {
            for _ in 0..5 {
                assert!(squares.of(laid.address()).is_some());
            }
            assert_eq!(references(resource.as_ptr()), alone + 1);
            squares.end_frame();
        }
        // a frame without a question
        squares.end_frame();
        assert_eq!(references(resource.as_ptr()), alone);
    }

    #[test]
    fn a_texture_made_anew_is_seen_in_the_next_frame() {
        let bench = Bench::new();
        let (first, second) = (bench.texture(|_| {}), bench.texture(|_| {}));
        let mut laid = Laid::around(&first);
        let mut squares = Squares::new();
        let before = squares.of(laid.address()).unwrap().heights.clone();
        squares.end_frame();
        laid.point_to(&second);
        let after = squares.of(laid.address()).unwrap().heights.clone();
        assert_ne!(before, after);
        drop(before);
        assert_eq!(references(first.as_ptr()), 1);

        // two textures at once are told apart
        let other = Laid::around(&first);
        assert_ne!(squares.of(other.address()).unwrap().heights, after);
        assert_eq!(squares.of(laid.address()).unwrap().heights, after);
    }
}
