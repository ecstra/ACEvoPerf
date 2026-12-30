//! The lists of ground tiles as the game hands them over, read as safe
//! slices.

use std::slice;

use super::kept::Taken;

/// The most tiles taken as a list of them, well past the 512 the game's
/// ground holds.
const MOST_TILES: i32 = 4096;

/// A list the game may leave out, as it passes one by a pointer.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(super) struct Optional<T> {
    pub(super) list: *mut T,
    pub(super) there: u8,
}

/// Where the lists lie, straight from the game's call.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lists {
    pub(super) count: i32,
    pub(super) places: *mut [f32; 3],
    pub(super) rotations: *const Optional<[f32; 3]>,
    pub(super) scales: *const Optional<[f32; 3]>,
    pub(super) marks: *const Optional<u16>,
}

/// The ground tiles of one frame.
pub struct GroundTiles<'a> {
    places: &'a mut [[f32; 3]],
    scales: &'a mut [[f32; 3]],
    marks: &'a [u16],
}

/// One ground tile. The game draws it at its place with heights of its own,
/// and takes the two values here for its culling alone.
#[derive(Debug, PartialEq)]
pub struct GroundTile<'a> {
    /// The corner with the least x and z, in metres.
    pub x: f32,
    pub z: f32,
    /// The detail level, zero for the finest.
    pub level: u8,
    /// The lowest point of the box it is culled by, in metres.
    pub lowest: &'a mut f32,
    /// The height of that box, in thousands of metres.
    pub height: &'a mut f32,
}

impl GroundTiles<'_> {
    pub fn iter_mut(&mut self) -> impl Iterator<Item = GroundTile<'_>> {
        self.places
            .iter_mut()
            .zip(self.scales.iter_mut())
            .zip(self.marks)
            .map(|(([x, lowest, z], [_, height, _]), mark)| {
                let [level, _square] = mark.to_le_bytes();
                GroundTile {
                    x: *x,
                    z: *z,
                    level,
                    lowest,
                    height,
                }
            })
    }
}

impl Lists {
    /// The lists as slices, where each is there and the count is one the
    /// game's ground could have.
    ///
    /// # Safety
    ///
    /// The pointers are the ones the game passes in its call. Each that is
    /// not null points at what its type says, `count` long, and nothing else
    /// touches the lists until the call is over.
    pub(super) unsafe fn tiles<'a>(self) -> Option<GroundTiles<'a>> {
        let count = usize::try_from(self.count)
            .ok()
            .filter(|_| (1..=MOST_TILES).contains(&self.count))?;
        // SAFETY: null or a pair of the game's, as this function asks.
        let scales = unsafe { self.scales.as_ref() }?;
        // SAFETY: as above.
        let marks = unsafe { self.marks.as_ref() }?;
        if self.places.is_null() || !scales.is_there() || !marks.is_there() {
            return None;
        }
        // SAFETY: the game's list of places, `count` long and its own thread's alone until the call is over.
        let places = unsafe { slice::from_raw_parts_mut(self.places, count) };
        // SAFETY: the game's list of scales, a separate one of the same length.
        let scales = unsafe { slice::from_raw_parts_mut(scales.list, count) };
        // SAFETY: the game's list of marks, a separate one of the same length.
        let marks = unsafe { slice::from_raw_parts(marks.list, count) };
        Some(GroundTiles {
            places,
            scales,
            marks,
        })
    }

    /// The lists as the game is about to pack them into `object`, each tile
    /// in a box that is `corners` large at a scale of one.
    ///
    /// # Safety
    ///
    /// As for `tiles`, whose answer is no longer used.
    pub(super) unsafe fn taken<'a>(self, object: usize, corners: [f32; 6]) -> Option<Taken<'a>> {
        // SAFETY: as this function asks.
        let tiles = unsafe { self.tiles() }?;
        // SAFETY: null or a pair of the game's, as this function asks.
        let rotations = unsafe { self.rotations.as_ref() }?;
        if !rotations.is_there() {
            return None;
        }
        // SAFETY: the game's list of rotations, a separate one of the same length.
        let rotations = unsafe { slice::from_raw_parts(rotations.list, tiles.places.len()) };
        Some(Taken {
            object,
            corners,
            places: tiles.places,
            rotations,
            scales: tiles.scales,
            marks: tiles.marks,
        })
    }
}

impl<T> Optional<T> {
    pub(super) fn is_there(&self) -> bool {
        self.there != 0 && !self.list.is_null()
    }
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use super::*;

    /// What the game holds as it makes the call.
    struct Held {
        places: Vec<[f32; 3]>,
        scales: Vec<[f32; 3]>,
        marks: Vec<u16>,
    }

    impl Held {
        fn two_tiles() -> Held {
            Held {
                places: vec![[64.0, 0.0, -32.0], [-4096.0, 0.0, 2048.0]],
                scales: vec![[1.0; 3], [64.0; 3]],
                marks: vec![0x0300, 0xFF06],
            }
        }
    }

    fn there<T>(list: &mut [T]) -> Optional<T> {
        Optional {
            list: list.as_mut_ptr(),
            there: 1,
        }
    }

    #[test]
    fn each_tile_gives_its_place_and_level_and_takes_a_new_height() {
        let mut held = Held::two_tiles();
        let scales = there(&mut held.scales);
        let marks = there(&mut held.marks);
        let lists = Lists {
            count: 2,
            places: held.places.as_mut_ptr(),
            rotations: ptr::null(),
            scales: &raw const scales,
            marks: &raw const marks,
        };
        // SAFETY: the lists are this test's own, two long, and live past the use.
        let mut tiles = unsafe { lists.tiles() }.unwrap();
        let mut seen = Vec::new();
        for (tile, new) in tiles.iter_mut().zip([100.0, 200.0]) {
            seen.push((tile.x, tile.z, tile.level));
            *tile.lowest = new;
            *tile.height = new / 1000.0;
        }
        assert_eq!(seen, [(64.0, -32.0, 0), (-4096.0, 2048.0, 6)]);
        assert_eq!(
            held.places,
            [[64.0, 100.0, -32.0], [-4096.0, 200.0, 2048.0]]
        );
        assert_eq!(held.scales, [[1.0, 0.1, 1.0], [64.0, 0.2, 64.0]]);
    }

    #[test]
    fn lists_that_are_not_whole_are_left_alone() {
        let mut held = Held::two_tiles();
        let scales = there(&mut held.scales);
        let marks = there(&mut held.marks);
        let no_scales = Optional { there: 0, ..scales };
        let null_marks = Optional {
            list: ptr::null_mut(),
            there: 1,
        };
        let whole = Lists {
            count: 2,
            places: held.places.as_mut_ptr(),
            rotations: ptr::null(),
            scales: &raw const scales,
            marks: &raw const marks,
        };
        let broken = [
            Lists { count: 0, ..whole },
            Lists { count: -1, ..whole },
            Lists {
                count: 4097,
                ..whole
            },
            Lists {
                places: ptr::null_mut(),
                ..whole
            },
            Lists {
                scales: ptr::null(),
                ..whole
            },
            Lists {
                marks: ptr::null(),
                ..whole
            },
            Lists {
                scales: &raw const no_scales,
                ..whole
            },
            Lists {
                marks: &raw const null_marks,
                ..whole
            },
        ];
        for lists in broken {
            // SAFETY: every pointer is null or this test's own, and a count past the lists is refused before any is read.
            assert!(unsafe { lists.tiles() }.is_none(), "{lists:?}");
        }
        // SAFETY: the lists are this test's own and two long.
        assert!(unsafe { whole.tiles() }.is_some());
    }

    #[test]
    fn what_the_game_packs_has_a_rotation_for_each_tile() {
        let mut held = Held::two_tiles();
        let scales = there(&mut held.scales);
        let marks = there(&mut held.marks);
        let mut turned = [[0.0; 3], [0.0, 90.0, 0.0]];
        let rotations = there(&mut turned);
        let none = Optional {
            there: 0,
            ..rotations
        };
        let lists = Lists {
            count: 2,
            places: held.places.as_mut_ptr(),
            rotations: &raw const rotations,
            scales: &raw const scales,
            marks: &raw const marks,
        };
        let corners = [0.0, 0.0, 0.0, 32.0, 1000.0, 32.0];
        // SAFETY: the lists are this test's own, two long, and live past the use.
        let taken = unsafe { lists.taken(0x1000, corners) };
        let packed = Taken {
            object: 0x1000,
            corners,
            places: &[[64.0, 0.0, -32.0], [-4096.0, 0.0, 2048.0]],
            rotations: &[[0.0; 3], [0.0, 90.0, 0.0]],
            scales: &[[1.0; 3], [64.0; 3]],
            marks: &[0x0300, 0xFF06],
        };
        assert_eq!(taken, Some(packed));
        for broken in [
            Lists { count: 0, ..lists },
            Lists {
                rotations: ptr::null(),
                ..lists
            },
            Lists {
                rotations: &raw const none,
                ..lists
            },
        ] {
            // SAFETY: as above, and what is not whole is refused before it is read.
            assert!(unsafe { broken.taken(0x1000, corners) }.is_none());
        }
    }
}
