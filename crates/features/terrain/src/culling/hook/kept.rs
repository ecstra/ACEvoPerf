//! Whether the ground is still as the game packed it last. It sorts and packs
//! every tile anew in each frame, half a millisecond the frame waits for,
//! while the list only changes as the camera comes to other tiles or a level
//! has loaded, about once a second at 100 km/h.

/// What the game packs, all that goes into it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Taken<'a> {
    /// The object the packed tiles go into.
    pub(super) object: usize,
    /// The box of a tile of scale one.
    pub(super) corners: [f32; 6],
    pub(super) places: &'a [[f32; 3]],
    pub(super) rotations: &'a [[f32; 3]],
    pub(super) scales: &'a [[f32; 3]],
    pub(super) marks: &'a [u16],
}

/// What lies in that object, in rows of 32 bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Packed<'a> {
    /// The box around all tiles.
    pub(super) bounds: [u32; 6],
    /// The boxes around the tiles, one for each 64 of them.
    pub(super) boxes: &'a [[u32; 8]],
    pub(super) tiles: &'a [[u32; 8]],
}

/// What was packed last, and what came of it.
#[derive(Debug)]
pub(super) struct Kept {
    object: usize,
    corners: [f32; 6],
    places: Vec<[f32; 3]>,
    rotations: Vec<[f32; 3]>,
    scales: Vec<[f32; 3]>,
    marks: Vec<u16>,
    /// Whether the game got to the end of packing it.
    is_packed: bool,
    bounds: [u32; 6],
    boxes: Vec<[u32; 8]>,
    tiles: Vec<[u32; 8]>,
}

impl Kept {
    pub(super) const fn new() -> Kept {
        Kept {
            object: 0,
            corners: [0.0; 6],
            places: Vec::new(),
            rotations: Vec::new(),
            scales: Vec::new(),
            marks: Vec::new(),
            is_packed: false,
            bounds: [0; 6],
            boxes: Vec::new(),
            tiles: Vec::new(),
        }
    }

    /// Whether packing `taken` would come to what lies in the object now.
    pub(super) fn holds(&self, taken: &Taken<'_>, now: &Packed<'_>) -> bool {
        self.is_packed && self.taken() == *taken && self.result() == *now
    }

    /// Notes what the game is about to pack.
    pub(super) fn note(&mut self, taken: &Taken<'_>) {
        self.is_packed = false;
        self.object = taken.object;
        self.corners = taken.corners;
        fill(&mut self.places, taken.places);
        fill(&mut self.rotations, taken.rotations);
        fill(&mut self.scales, taken.scales);
        fill(&mut self.marks, taken.marks);
    }

    /// Notes what came of the tiles noted last.
    pub(super) fn packed(&mut self, now: &Packed<'_>) {
        self.bounds = now.bounds;
        fill(&mut self.boxes, now.boxes);
        fill(&mut self.tiles, now.tiles);
        self.is_packed = true;
    }

    fn taken(&self) -> Taken<'_> {
        Taken {
            object: self.object,
            corners: self.corners,
            places: &self.places,
            rotations: &self.rotations,
            scales: &self.scales,
            marks: &self.marks,
        }
    }

    fn result(&self) -> Packed<'_> {
        Packed {
            bounds: self.bounds,
            boxes: &self.boxes,
            tiles: &self.tiles,
        }
    }
}

/// Puts `new` in the place of what `list` holds, in the room it has.
fn fill<T: Copy>(list: &mut Vec<T>, new: &[T]) {
    list.clear();
    list.extend_from_slice(new);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two tiles, packed.
    fn two_tiles() -> Kept {
        let mut kept = Kept::new();
        kept.note(&Taken {
            object: 0x1000,
            corners: [0.0, 0.0, 0.0, 32.0, 1_000.0, 32.0],
            places: &[[64.0, 12.0, -32.0], [128.0, 7.0, 0.0]],
            rotations: &[[0.0; 3]; 2],
            scales: &[[1.0, 0.1, 1.0], [2.0, 0.2, 2.0]],
            marks: &[0x0300, 0x0301],
        });
        kept.packed(&Packed {
            bounds: [1, 2, 3, 4, 5, 6],
            boxes: &[[7; 8]],
            tiles: &[[8; 8], [9; 8]],
        });
        kept
    }

    fn holds(kept: &Kept, now: &Kept) -> bool {
        kept.holds(&now.taken(), &now.result())
    }

    #[test]
    fn the_same_tiles_are_not_packed_again() {
        assert!(holds(&two_tiles(), &two_tiles()));
    }

    #[test]
    fn whatever_is_another_has_them_packed() {
        let changes: [fn(&mut Kept); 13] = [
            |now| now.object += 8,
            |now| now.corners[4] = 900.0,
            // the camera came to other tiles
            |now| now.places[1][0] = 160.0,
            // the true height of one is known now
            |now| now.places[0][1] = 11.0,
            |now| now.scales[1][1] = 0.3,
            |now| now.rotations[1][2] = 90.0,
            // a finer level of one is there
            |now| now.marks[1] = 0x0300,
            |now| {
                now.places.pop();
                now.rotations.pop();
                now.scales.pop();
                now.marks.pop();
            },
            // the object is a new one in the old one's place, or somebody wrote into it
            |now| now.bounds[5] = 0,
            |now| now.boxes[0][0] = 0,
            |now| now.boxes.clear(),
            |now| now.tiles[1][7] = 0,
            |now| now.tiles.push([0; 8]),
        ];
        let kept = two_tiles();
        for (index, change) in changes.into_iter().enumerate() {
            let mut now = two_tiles();
            change(&mut now);
            assert!(!holds(&kept, &now), "change {index}");
        }
    }

    #[test]
    fn a_change_is_kept_in_its_turn() {
        let mut kept = two_tiles();
        let mut now = two_tiles();
        now.places[0][0] = 96.0;
        now.tiles[0] = [10; 8];
        kept.note(&now.taken());
        kept.packed(&now.result());
        assert!(holds(&kept, &now));
        assert!(!holds(&kept, &two_tiles()));
    }

    #[test]
    fn nothing_is_there_until_the_game_has_packed_it() {
        let now = two_tiles();
        assert!(!holds(&Kept::new(), &Kept::new()));
        let mut kept = two_tiles();
        kept.note(&now.taken());
        assert!(!holds(&kept, &now));
        kept.packed(&now.result());
        assert!(holds(&kept, &now));
    }
}
