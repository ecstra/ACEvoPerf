//! Where on a path somebody is who has walked so far, worked out as the game
//! does it, to the last bit. A path has pieces of known lengths, and each
//! piece is walked in steps of the same part of it but of different lengths.

use std::collections::HashMap;

/// The pieces whose steps are kept, some 5 MB of them, where a drive of five
/// minutes passed 2,000. Past that all are measured anew.
const KEPT: usize = 8_192;

/// What tells one piece of a path from another, and from another path that
/// stands at the same place in memory later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Print {
    /// The path's points and the lengths of its pieces, by their places, and
    /// how many points there are.
    pub points: usize,
    pub lengths: usize,
    pub count: u32,
    /// The length of the piece and of the whole path, as their bits.
    pub length: u32,
    pub whole: u32,
    /// How the path stands in the world, as the bits of its matrix.
    pub stands: [u32; 16],
}

/// Which piece of these lengths a way of `wanted` ends on, and how long all
/// pieces before it are together.
pub fn piece(lengths: &[f32], wanted: f32) -> (usize, f32) {
    let (mut before, mut piece) = (0.0, 0);
    // the last one is where a way ends that is longer than all
    let all_but_the_last = lengths.len().saturating_sub(1);
    for length in lengths.iter().take(all_but_the_last) {
        let next = before + length;
        if !is_past(wanted, next) {
            break;
        }
        before = next;
        piece += 1;
    }
    (piece, before)
}

/// Whether a way goes on behind the place `end`.
// #[gamma::skip(reason = "a way that ends right where two pieces meet is at the same place on either")]
fn is_past(wanted: f32, end: f32) -> bool {
    wanted > end
}

/// How much of its piece a way of `wanted` has gone, where the pieces before
/// are `before` long and this one has these steps.
pub fn part(steps: &[f32], before: f32, wanted: f32) -> f32 {
    let mut gone = before;
    let mut number = 0.0;
    for step in steps {
        let next = gone + step;
        if *step > 0.0 && next >= wanted {
            return ((wanted - gone) / step + number) / count(steps.len());
        }
        gone = next;
        number += 1.0;
    }
    1.0
}

/// The parts of a piece that its steps end at, for as many steps.
pub fn ends(steps: u16) -> impl Iterator<Item = f32> {
    (1..=steps).map(move |step| f32::from(step) / f32::from(steps))
}

/// How long the step from one place to the next is.
pub fn step(from: [f32; 3], to: [f32; 3]) -> f32 {
    let [x, y, z] = [from[0] - to[0], from[1] - to[1], from[2] - to[2]];
    (y * y + x * x + z * z).sqrt()
}

/// A number of steps, which is a `u16` at the most.
fn count(steps: usize) -> f32 {
    u16::try_from(steps).map_or(f32::NAN, f32::from)
}

/// The steps of the pieces that were walked so far.
#[derive(Debug, Default)]
pub struct Kept {
    pieces: HashMap<(usize, usize), (Print, Vec<f32>)>,
    pub measured: u64,
    pub asked: u64,
}

impl Kept {
    /// The part of the piece, where its steps are kept.
    pub fn part(
        &mut self,
        path: usize,
        piece: usize,
        print: &Print,
        before: f32,
        wanted: f32,
    ) -> Option<f32> {
        self.asked = self.asked.saturating_add(1);
        let (own, steps) = self.pieces.get(&(path, piece))?;
        (own == print).then(|| part(steps, before, wanted))
    }

    /// Keeps the steps of a piece that was measured.
    pub fn keep(&mut self, path: usize, piece: usize, print: Print, steps: Vec<f32>) {
        if self.pieces.len() >= KEPT {
            self.pieces.clear();
        }
        self.measured = self.measured.saturating_add(1);
        self.pieces.insert((path, piece), (print, steps));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's own way, put down from its code, where `at` gives the place
    /// at a part of a piece.
    fn game(
        lengths: &[f32],
        steps: u16,
        wanted: f32,
        at: impl Fn(usize, f32) -> [f32; 3],
    ) -> (usize, f32) {
        let (mut sum, mut piece) = (0.0_f32, 0);
        while piece + 1 < lengths.len() {
            let next = sum + lengths[piece];
            if wanted <= next {
                break;
            }
            sum = next;
            piece += 1;
        }
        let mut from = at(piece, 0.0);
        for number in 0..steps {
            let to = at(piece, f32::from(number + 1) / f32::from(steps));
            let [x, y, z] = [from[0] - to[0], from[1] - to[1], from[2] - to[2]];
            let long = (y * y + x * x + z * z).sqrt();
            let next = long + sum;
            if long > 0.0 && next >= wanted {
                let part = (wanted - sum) / long + f32::from(number);
                return (piece, part / f32::from(steps));
            }
            sum = next;
            from = to;
        }
        (piece, 1.0)
    }

    /// A path that winds and whose steps are of different lengths.
    fn at(piece: usize, part: f32) -> [f32; 3] {
        let way = f32::from(u8::try_from(piece).unwrap()) + part * part;
        [
            7_000.0 + way * 31.0,
            600.0 + way.sin(),
            -4_900.0 + (way * 2.0).cos() * 9.0,
        ]
    }

    fn measured(piece: usize, steps: u16) -> Vec<f32> {
        let mut from = at(piece, 0.0);
        ends(steps)
            .map(|end| {
                let to = at(piece, end);
                step(std::mem::replace(&mut from, to), to)
            })
            .collect()
    }

    #[test]
    fn a_way_ends_where_the_game_has_it_to_the_last_bit() {
        for steps in [1, 2, 20, 100] {
            let lengths: Vec<f32> = (0..5)
                .map(|own| measured(own, steps).iter().sum())
                .collect();
            let whole: f32 = lengths.iter().sum();
            for wanted in 0..2_000_u16 {
                // from before its start to behind its end
                let wanted = whole * (f32::from(wanted) / 1_900.0 - 0.02);
                let (own, before) = piece(&lengths, wanted);
                let part = part(&measured(own, steps), before, wanted);
                let (game_piece, game_part) = game(&lengths, steps, wanted, at);
                assert_eq!(own, game_piece, "{wanted}");
                assert_eq!(part.to_bits(), game_part.to_bits(), "{wanted} in {steps}");
            }
        }
    }

    #[test]
    fn steps_of_no_length_are_passed_and_a_path_without_pieces_has_the_first() {
        // two points at one place, then a metre
        assert_eq!(part(&[0.0, 1.0], 0.0, 0.0), 0.5);
        assert_eq!(part(&[0.0, 1.0], 3.0, 3.5), 0.75);
        assert_eq!(part(&[0.0, 0.0], 3.0, 3.0), 1.0);
        assert_eq!(part(&[], 0.0, 1.0), 1.0);
        assert_eq!(piece(&[], 4.0), (0, 0.0));
        assert_eq!(piece(&[2.0], 4.0), (0, 0.0));
        assert_eq!(piece(&[2.0, 3.0, 9.0], 5.5), (2, 5.0));
        assert_eq!(piece(&[2.0, 3.0, 9.0], f32::NAN), (0, 0.0));
    }

    const PRINT: Print = Print {
        points: 0x1000,
        lengths: 0x2000,
        count: 9,
        length: 5,
        whole: 50,
        stands: [7; 16],
    };

    #[test]
    fn kept_steps_are_those_of_the_same_piece_alone() {
        let mut kept = Kept::default();
        assert_eq!(kept.part(1, 2, &PRINT, 0.0, 1.0), None);
        kept.keep(1, 2, PRINT, vec![1.0, 3.0]);
        assert_eq!(kept.part(1, 2, &PRINT, 0.0, 1.0), Some(0.5));
        // another path, another piece, and another path at the same place
        assert_eq!(kept.part(3, 2, &PRINT, 0.0, 1.0), None);
        assert_eq!(kept.part(1, 3, &PRINT, 0.0, 1.0), None);
        let mut stands = PRINT.stands;
        stands[12] = 8;
        for other in [
            Print { points: 0, ..PRINT },
            Print {
                lengths: 0,
                ..PRINT
            },
            Print { count: 8, ..PRINT },
            Print { length: 6, ..PRINT },
            Print { whole: 51, ..PRINT },
            Print { stands, ..PRINT },
        ] {
            assert_eq!(kept.part(1, 2, &other, 0.0, 1.0), None, "{other:?}");
        }
        assert_eq!((kept.asked, kept.measured), (10, 1));
    }

    #[test]
    fn what_is_kept_is_bounded() {
        let mut kept = Kept::default();
        for path in 0..KEPT {
            kept.keep(path, 0, PRINT, vec![1.0]);
        }
        assert_eq!(kept.pieces.len(), KEPT);
        kept.keep(KEPT, 0, PRINT, vec![1.0]);
        assert_eq!(kept.pieces.len(), 1);
        assert!(kept.part(KEPT, 0, &PRINT, 0.0, 0.5).is_some());
    }

    #[test]
    fn more_steps_than_can_be_counted_are_no_part() {
        assert!(count(70_000).is_nan());
        assert_eq!(count(100), 100.0);
        assert_eq!(ends(4).collect::<Vec<_>>(), [0.25, 0.5, 0.75, 1.0]);
    }
}
