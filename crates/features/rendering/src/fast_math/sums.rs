//! The sums themselves, in the very order the game does them, so that each
//! comes out the same to the last bit. Written for whole rows of numbers,
//! which the compiler does four at a time.

/// Four columns of four numbers, as the game lays them out.
pub type Matrix = [[f32; 4]; 4];

/// The matrix that changes nothing.
pub const UNCHANGED: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// The matrix that does what `second` does and then what `first` does.
#[inline]
pub fn product(first: &Matrix, second: &Matrix) -> Matrix {
    let [x, y, z, w] = first;
    second.map(|[by_x, by_y, by_z, by_w]| {
        let mut column = x.map(|number| number * by_x);
        for (axis, by) in [(y, by_y), (z, by_z), (w, by_w)] {
            for (sum, number) in column.iter_mut().zip(axis) {
                *sum += number * by;
            }
        }
        column
    })
}

/// The middle of the box between two corners, and how far they are from it.
#[expect(
    clippy::manual_midpoint,
    reason = "the standard library's rounds another way, and this has to be the game's to the last bit"
)]
#[inline]
pub fn middle_and_reach(corner: [f32; 3], other: [f32; 3]) -> ([f32; 3], f32) {
    let [x, y, z] = corner;
    let [other_x, other_y, other_z] = other;
    let middle = [
        (x + other_x) * 0.5,
        (y + other_y) * 0.5,
        (z + other_z) * 0.5,
    ];
    let [middle_x, middle_y, middle_z] = middle;
    let (x, y, z) = (x - middle_x, y - middle_y, z - middle_z);
    (middle, (y * y + x * x + z * z).sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_product_does_the_second_and_then_the_first() {
        // a turn by a quarter about the third axis, twice as large
        let turn = [
            [0.0, 2.0, 0.0, 0.0],
            [-2.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 2.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        // a step of 10, 20 and 30
        let step = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [10.0, 20.0, 30.0, 1.0],
        ];
        // the turn keeps its place and then takes the step
        let mut turned_then_moved = turn;
        turned_then_moved[3] = [10.0, 20.0, 30.0, 1.0];
        assert_eq!(product(&step, &turn), turned_then_moved);
        // the step is taken along and turned with all else
        let mut moved_then_turned = turn;
        moved_then_turned[3] = [-40.0, 20.0, 60.0, 1.0];
        assert_eq!(product(&turn, &step), moved_then_turned);
    }

    #[test]
    fn every_number_of_both_counts() {
        let first = [
            [1.0, 2.0, 3.0, 4.0],
            [5.0, 6.0, 7.0, 8.0],
            [9.0, 10.0, 11.0, 12.0],
            [13.0, 14.0, 15.0, 16.0],
        ];
        let second = [
            [1.0, 10.0, 100.0, 1_000.0],
            [2.0, 20.0, 200.0, 2_000.0],
            [0.5, 0.0, 0.0, 4.0],
            [0.0, 0.0, 1.0, 1.0],
        ];
        assert_eq!(
            product(&first, &second),
            [
                [13_951.0, 15_062.0, 16_173.0, 17_284.0],
                [27_902.0, 30_124.0, 32_346.0, 34_568.0],
                [52.5, 57.0, 61.5, 66.0],
                [22.0, 24.0, 26.0, 28.0],
            ]
        );
        assert_eq!(product(&first, &UNCHANGED), first);
        assert_eq!(product(&UNCHANGED, &second), second);
    }

    #[test]
    fn a_box_reaches_from_its_middle_to_its_corners() {
        // sides of 4, 8 and 16, half of which are 2, 4 and 8
        let half = f32::sqrt(4.0 + 16.0 + 64.0);
        assert_eq!(
            middle_and_reach([1.0, 2.0, 3.0], [5.0, 10.0, 19.0]),
            ([3.0, 6.0, 11.0], half)
        );
        // whichever corner comes first
        assert_eq!(
            middle_and_reach([5.0, 10.0, 19.0], [1.0, 2.0, 3.0]),
            ([3.0, 6.0, 11.0], half)
        );
        assert_eq!(middle_and_reach([0.0; 3], [0.0; 3]), ([0.0; 3], 0.0));
    }
}
