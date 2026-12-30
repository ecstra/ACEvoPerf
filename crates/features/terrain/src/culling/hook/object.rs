//! The object the game packs the ground's tiles into, and what its packing
//! takes beside the lists.

use std::slice;

use super::kept::Packed;

/// The most rows taken as such, well past the 512 tiles the game's ground
/// holds.
const MOST_ROWS: usize = 4096;

/// One list of the object, from its first row to behind its last.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(super) struct Rows {
    first: *const [u32; 8],
    end: *const [u32; 8],
    room: *const [u32; 8],
}

#[repr(C)]
pub(super) struct Object {
    /// The mark that the card has not been sent the tiles, their count and
    /// what else is not looked at.
    before: [u8; 0x28],
    bounds: [u32; 6],
    between: [u8; 0x14],
    /// Whether anything was packed into it since it was made or emptied.
    is_filled: u8,
    rest: [u8; 0x6B],
    boxes: Rows,
    tiles: Rows,
}

/// A turn for all tiles together, which the ground has never had.
#[repr(C)]
pub(super) struct Turn {
    matrix: [f32; 16],
    there: u8,
}

/// The box of a tile of scale one, behind the pointer every such object of
/// the game begins with.
#[repr(C)]
pub(super) struct Corners {
    methods: usize,
    box_of_one: [f32; 6],
}

impl Rows {
    /// The rows, where the list says of itself that it has some or none.
    ///
    /// # Safety
    ///
    /// The list is one of an object the game made, and nothing changes it for
    /// as long as the answer is used.
    unsafe fn all<'a>(self) -> Option<&'a [[u32; 8]]> {
        let bytes = self.end.addr().checked_sub(self.first.addr())?;
        let count = bytes / size_of::<[u32; 8]>();
        if count == 0 {
            return Some(&[]);
        }
        if self.first.is_null() || count > MOST_ROWS {
            return None;
        }
        // SAFETY: the game's list holds as many rows from its first to its end, as this function asks.
        Some(unsafe { slice::from_raw_parts(self.first, count) })
    }
}

impl Object {
    /// What lies in the object at `this`, where anything was packed into it.
    ///
    /// # Safety
    ///
    /// Null or the object the game passes in its call, and nothing changes it
    /// for as long as the answer is used.
    pub(super) unsafe fn packed<'a>(this: *const Object) -> Option<Packed<'a>> {
        // SAFETY: null or the game's object, as this function asks.
        let object = unsafe { this.as_ref() }?;
        if object.is_filled == 0 {
            return None;
        }
        // SAFETY: a list of that object, as this function asks.
        let boxes = unsafe { object.boxes.all() }?;
        // SAFETY: as above.
        let tiles = unsafe { object.tiles.all() }?;
        Some(Packed {
            bounds: object.bounds,
            boxes,
            tiles,
        })
    }
}

impl Turn {
    /// Whether the tiles are to be turned.
    pub(super) fn is_there(&self) -> bool {
        self.there != 0
    }
}

impl Corners {
    pub(super) fn box_of_one(&self) -> [f32; 6] {
        self.box_of_one
    }
}

/// Made up ones for the tests of this fix.
#[cfg(test)]
pub(super) mod made_up {
    use std::ptr;

    use super::*;

    pub(crate) const CORNERS: Corners = Corners {
        methods: 0,
        box_of_one: [0.0, 0.0, 0.0, 32.0, 1000.0, 32.0],
    };

    pub(crate) fn turn(there: u8) -> Turn {
        Turn {
            matrix: [0.0; 16],
            there,
        }
    }

    fn rows(rows: &[[u32; 8]]) -> Rows {
        let span = rows.as_ptr_range();
        Rows {
            first: span.start,
            end: span.end,
            room: span.end,
        }
    }

    impl Object {
        pub(crate) fn empty() -> Object {
            let none = Rows {
                first: ptr::null(),
                end: ptr::null(),
                room: ptr::null(),
            };
            Object {
                before: [0; 0x28],
                bounds: [0; 6],
                between: [0; 0x14],
                is_filled: 0,
                rest: [0; 0x6B],
                boxes: none,
                tiles: none,
            }
        }

        /// Packs as the game does, into rows that live elsewhere.
        pub(crate) fn fill(&mut self, bounds: [u32; 6], boxes: &[[u32; 8]], tiles: &[[u32; 8]]) {
            self.is_filled = 1;
            self.bounds = bounds;
            self.boxes = rows(boxes);
            self.tiles = rows(tiles);
        }

        pub(crate) fn empty_it(&mut self) {
            self.is_filled = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::mem::offset_of;
    use std::ptr;

    use super::*;

    #[test]
    fn every_part_lies_where_the_game_has_it() {
        assert_eq!(offset_of!(Object, bounds), 0x28);
        assert_eq!(offset_of!(Object, is_filled), 0x54);
        assert_eq!(offset_of!(Object, boxes), 0xC0);
        assert_eq!(offset_of!(Object, tiles), 0xD8);
        assert_eq!(size_of::<Object>(), 0xF0);
        assert_eq!(offset_of!(Turn, there), 0x40);
        assert_eq!(offset_of!(Corners, box_of_one), 0x8);
        let own = made_up::CORNERS.box_of_one();
        assert_eq!(own, [0.0, 0.0, 0.0, 32.0, 1000.0, 32.0]);
    }

    #[test]
    fn an_object_tells_what_was_packed_into_it() {
        let mut object = Object::empty();
        // SAFETY: the object is this test's own.
        assert_eq!(unsafe { Object::packed(&raw const object) }, None);
        // SAFETY: a null pointer is one the function takes.
        assert_eq!(unsafe { Object::packed(ptr::null()) }, None);

        let (boxes, tiles) = ([[1; 8]], [[2; 8], [3; 8]]);
        object.fill([4; 6], &boxes, &tiles);
        let packed = Packed {
            bounds: [4; 6],
            boxes: &boxes,
            tiles: &tiles,
        };
        // SAFETY: the object and its rows are this test's own.
        assert_eq!(unsafe { Object::packed(&raw const object) }, Some(packed));

        object.empty_it();
        // SAFETY: as above.
        assert_eq!(unsafe { Object::packed(&raw const object) }, None);
    }

    #[test]
    fn a_list_as_long_as_any_may_be_is_read() {
        let many = vec![[7; 8]; MOST_ROWS];
        let span = many.as_ptr_range();
        let list = Rows {
            first: span.start,
            end: span.end,
            room: span.end,
        };
        // SAFETY: the rows are this test's own.
        let seen = unsafe { list.all() };
        assert_eq!(seen.map(<[_]>::len), Some(MOST_ROWS));
    }

    #[test]
    fn a_list_that_makes_no_sense_is_not_read() {
        let row = [[7; 8]];
        let start = row.as_ptr();
        let list = |first: *const [u32; 8], end: usize| Rows {
            first,
            end: ptr::without_provenance(end),
            room: ptr::null(),
        };
        let nothing: &[[u32; 8]] = &[];
        for (rows, seen) in [
            (list(ptr::null(), 0), Some(nothing)),
            (list(start, start.addr()), Some(nothing)),
            (list(start, start.addr() + 32), Some(&row[..])),
            (list(start, start.addr() - 32), None),
            (list(ptr::null(), 32), None),
            (list(start, start.addr() + 32 * 4097), None),
        ] {
            // SAFETY: one that holds more than the row of this test is refused before it is read.
            assert_eq!(unsafe { rows.all() }, seen, "{rows:?}");
        }
    }
}
