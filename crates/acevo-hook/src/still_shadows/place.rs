//! Where a picture of the sun's shadows lies in the world, and whether it
//! still holds what the camera sees. All pictures of a frame share one space
//! that is turned like the sun's light, and each is a box in it, which the
//! game says by a scale and an offset.

/// How far three directions may be from standing upright on each other before
/// the space is taken for something the mod does not know. The world is some
/// thousands of metres wide, so this is a few centimetres at its edge.
const CROOKED: f64 = 1e-5;

type Point = [f64; 3];

/// The space all pictures of a frame lie in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Space {
    /// The world's three directions as the space has them.
    along: [Point; 3],
    shift: Point,
}

/// A box in such a space, as the lighting finds a picture. A place in the
/// space has the offset added and is then scaled, and lies in the picture
/// between nought and one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lies {
    pub(super) scale: [f32; 3],
    pub(super) offset: [f32; 3],
}

/// Where a picture that is kept lies in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Kept {
    /// Two corners of its box, where the picture is nought and where it is
    /// one.
    corners: [Point; 2],
    /// The directions of the space it was drawn in.
    along: [Point; 3],
}

impl Space {
    /// The game's own matrix, whose fourth row is the shift, or nothing where
    /// it does more than turn and shift.
    pub(super) fn of(matrix: &[f32; 16]) -> Option<Space> {
        let (rows, _) = matrix.as_chunks::<4>();
        let [first, second, third, shift] = rows else {
            return None;
        };
        let split = |[x, y, z, last]: [f32; 4]| ([x, y, z].map(f64::from), f64::from(last));
        let [(first, no), (second, none), (third, nought), (shift, one)] =
            [*first, *second, *third, *shift].map(split);
        let turns = [first, second, third]
            .map(|own| dot(own, own) - 1.0)
            .into_iter()
            .chain([dot(first, second), dot(second, third), dot(third, first)])
            .chain([no, none, nought, one - 1.0])
            .all(|off| off.abs() < CROOKED);
        let known = shift.iter().all(|shift| shift.is_finite());
        (turns && known).then_some(Space {
            along: [first, second, third],
            shift,
        })
    }

    /// Where a place in the world lies in the space.
    fn in_it(&self, place: Point) -> Point {
        let mut own = self.shift;
        for (way, along) in place.into_iter().zip(self.along) {
            for (own, along) in own.iter_mut().zip(along) {
                *own += way * along;
            }
        }
        own
    }

    /// Where the middle of a picture lies in the world, for a test that plays
    /// the lighting.
    #[cfg(feature = "software-gpu")]
    pub(super) fn middle(&self, lies: &Lies) -> Option<[f32; 3]> {
        let [near, far] = lies.corners()?.map(|corner| self.in_world(corner));
        let mut middle = [0.0; 3];
        for (own, (near, far)) in middle.iter_mut().zip(near.into_iter().zip(far)) {
            *own = narrow(f64::midpoint(near, far));
        }
        Some(middle)
    }

    /// Where a place in the space lies in the world.
    fn in_world(&self, place: Point) -> Point {
        let from_middle = less(place, self.shift);
        self.along.map(|along| dot(along, from_middle))
    }
}

impl Lies {
    /// The two corners of the box in the space, or nothing where it has no
    /// size.
    fn corners(&self) -> Option<[Point; 2]> {
        let [near, far] = [0.0, 1.0].map(|at| {
            let mut corner = self.offset.map(|offset| -f64::from(offset));
            for (own, scale) in corner.iter_mut().zip(self.scale) {
                *own += at / f64::from(scale);
            }
            corner
        });
        let sized = near.iter().chain(&far).all(|own| own.is_finite());
        sized.then_some([near, far])
    }
}

impl Kept {
    pub(super) fn of(space: &Space, lies: &Lies) -> Option<Kept> {
        let corners = lies.corners()?.map(|corner| space.in_world(corner));
        Some(Kept {
            corners,
            along: space.along,
        })
    }

    /// How the lighting finds it in the space of another frame.
    pub(super) fn in_space(&self, space: &Space) -> Lies {
        let [near, far] = self.corners.map(|corner| space.in_it(corner));
        let mut lies = Lies {
            scale: [0.0; 3],
            offset: [0.0; 3],
        };
        let sides = near.into_iter().zip(far);
        for ((scale, offset), (near, far)) in lies.scale.iter_mut().zip(&mut lies.offset).zip(sides)
        {
            *scale = narrow(1.0 / (far - near));
            *offset = narrow(-near);
        }
        lies
    }

    /// Whether its box holds all of the one the game would draw now.
    pub(super) fn holds(&self, space: &Space, now: &Lies) -> bool {
        let Some([near, far]) = now.corners() else {
            return false;
        };
        let [own_near, own_far] = self.corners.map(|corner| space.in_it(corner));
        let own = own_near.into_iter().zip(own_far);
        own.zip(near.into_iter().zip(far))
            .all(|((a, b), (from, to))| a.min(b) <= from.min(to) && a.max(b) >= from.max(to))
    }

    /// How far the light has turned since, in degrees.
    pub(super) fn turned(&self, space: &Space) -> f64 {
        let apart = self.along.iter().zip(space.along).map(|(own, now)| {
            let gap = less(*own, now);
            // the gap between the ends of two directions, half of it a sine
            2.0 * (dot(gap, gap).sqrt() / 2.0).min(1.0).asin()
        });
        apart.fold(0.0, f64::max).to_degrees()
    }
}

fn dot([ax, ay, az]: Point, [bx, by, bz]: Point) -> f64 {
    ax * bx + ay * by + az * bz
}

fn less([ax, ay, az]: Point, [bx, by, bz]: Point) -> Point {
    [ax - bx, ay - by, az - bz]
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the game's own numbers have no more places"
)]
fn narrow(number: f64) -> f32 {
    number as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shared matrix of a captured frame, with its shift moved on by
    /// this. It was printed to five places, so its directions are set upright
    /// on each other again.
    fn traffic(by: [f64; 3]) -> [f32; 16] {
        let long = |own: Point| own.map(|along| along / dot(own, own).sqrt());
        let first = long([-0.88493, 0.3607, 0.29462]);
        let second = [0.0, -0.63259, 0.77448];
        let slant = dot(second, first);
        let second = long(less(second, first.map(|along| along * slant)));
        let ([ax, ay, az], [bx, by_, bz]) = (first, second);
        let third = [ay * bz - az * by_, az * bx - ax * bz, ax * by_ - ay * bx];
        let shift = [-436.246_22 + by[0], 148.080_78 + by[1], 194.714_46 + by[2]];
        let mut matrix = [0.0; 16];
        let rows = matrix.chunks_mut(4).zip([first, second, third, shift]);
        for (own, row) in rows {
            own[..3].copy_from_slice(&row.map(narrow));
        }
        matrix[15] = 1.0;
        matrix
    }

    fn space() -> Space {
        shifted([0.0; 3])
    }

    /// The same light seen from elsewhere, so only the shift differs.
    fn shifted(by: [f64; 3]) -> Space {
        Space::of(&traffic(by)).unwrap()
    }

    /// A box of this width with its middle here in the space.
    fn around(middle: [f32; 3], width: f32) -> Lies {
        Lies {
            // the game's own is upside down along the first direction
            scale: [-1.0 / width, 1.0 / width, 1.0 / width],
            offset: [
                -(middle[0] + width / 2.0),
                width / 2.0 - middle[1],
                width / 2.0 - middle[2],
            ],
        }
    }

    #[track_caller]
    fn near(own: [f32; 3], expected: [f32; 3], within: f32) {
        let gap = own.iter().zip(expected).map(|(a, b)| (a - b).abs());
        let most = gap.fold(0.0, f32::max);
        assert!(most <= within, "{own:?} against {expected:?}");
    }

    #[test]
    fn a_picture_that_is_kept_is_found_where_it_was_drawn() {
        let lies = around([2500.0, 3440.0, 3540.0], 152.0);
        let kept = Kept::of(&space(), &lies).unwrap();
        let same = kept.in_space(&space());
        near(same.scale, lies.scale, 1e-7);
        near(same.offset, lies.offset, 1e-3);
        // where the space moves on, the picture stays with the world
        let by = [3.0, -40.0, 0.5];
        let later = kept.in_space(&shifted(by));
        near(later.scale, lies.scale, 1e-7);
        let [x, y, z] = lies.offset;
        near(later.offset, [x - 3.0, y + 40.0, z - 0.5], 2e-3);
    }

    #[test]
    fn a_place_of_the_world_is_found_in_the_space_and_back() {
        let place = [2896.0, 12.5, -3576.0];
        let [x, y, z] = space().in_it(place);
        // each direction of the space stands in a column of the matrix
        let number = |at: usize| f64::from(traffic([0.0; 3])[at]);
        let expected = number(0) * 2896.0 + number(4) * 12.5 + number(8) * -3576.0 + number(12);
        assert!((x - expected).abs() < 1e-2, "{x}");
        let back = space().in_world([x, y, z]);
        let gap = back.iter().zip(place).map(|(a, b)| (a - b).abs());
        assert!(gap.fold(0.0, f64::max) < 0.1, "{back:?}");
    }

    #[test]
    fn a_kept_box_holds_the_new_one_until_it_leaves_it() {
        let middle = [2500.0, 3440.0, 3540.0];
        let kept = Kept::of(&space(), &around(middle, 158.0)).unwrap();
        // three metres are free on every side
        let cases = [
            ([0.0, 0.0, 0.0], true),
            ([2.9, 0.0, 0.0], true),
            ([-2.9, 2.9, -2.9], true),
            ([3.1, 0.0, 0.0], false),
            ([-3.1, 0.0, 0.0], false),
            ([0.0, 3.1, 0.0], false),
            ([0.0, -3.1, 0.0], false),
            ([0.0, 0.0, 3.1], false),
            ([0.0, 0.0, -3.1], false),
        ];
        for (by, holds) in cases {
            let [x, y, z] = middle;
            let [on_x, on_y, on_z] = by;
            let now = around([x + on_x, y + on_y, z + on_z], 152.0);
            assert_eq!(kept.holds(&space(), &now), holds, "{by:?}");
        }
        // the same box in a space that moved on
        let by = [100.0, 200.0, 300.0];
        let now = around([2600.0, 3640.0, 3840.0], 152.0);
        assert!(kept.holds(&shifted(by), &now));
        assert!(!kept.holds(&space(), &now));
        // a larger one never fits, and one without a size is no box
        assert!(!kept.holds(&space(), &around(middle, 159.0)));
        let none = Lies {
            scale: [0.0; 3],
            offset: [0.0; 3],
        };
        assert!(!kept.holds(&space(), &none));
        assert_eq!(Kept::of(&space(), &none), None);
    }

    /// A light that is turned around the first direction by this many degrees.
    fn turned_by(degrees: f32) -> [f32; 16] {
        let (sine, cosine) = degrees.to_radians().sin_cos();
        [
            1.0, 0.0, 0.0, 0.0, //
            0.0, cosine, sine, 0.0, //
            0.0, -sine, cosine, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ]
    }

    #[test]
    fn the_turn_of_the_light_is_told_in_degrees() {
        let straight = Space::of(&turned_by(0.0)).unwrap();
        let kept = Kept::of(&straight, &around([0.0; 3], 100.0)).unwrap();
        for degrees in [0.0_f32, 0.05, 1.0, 30.0, 180.0] {
            let turned = kept.turned(&Space::of(&turned_by(degrees)).unwrap());
            let gap = (turned - f64::from(degrees)).abs();
            assert!(gap < 1e-3, "{turned} for {degrees}");
        }
    }

    #[test]
    fn a_matrix_that_does_more_than_turn_and_shift_is_no_space() {
        let with = |at: usize, number: f32| {
            let mut matrix = turned_by(10.0);
            matrix[at] = number;
            Space::of(&matrix)
        };
        assert!(Space::of(&turned_by(10.0)).is_some());
        // a length, a slant, something for the last column and no shift at all
        for (at, number) in [
            (0, 1.1),
            (5, 0.5),
            (10, 0.5),
            (1, 0.1),
            (2, 0.1),
            (6, 0.9),
            (3, 0.1),
            (7, 0.1),
            (11, 0.1),
            (15, 0.0),
            (12, f32::NAN),
            (13, f32::INFINITY),
        ] {
            assert_eq!(with(at, number), None, "{number} at {at}");
        }
        assert!(with(14, 5000.0).is_some());
    }
}
