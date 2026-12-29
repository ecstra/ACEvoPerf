//! Plays the game's own walk over the ground against the rules, at thousands
//! of places of the car, with blocks missing, late, failed and crowded out.
//! No spot may be left without a tile, none may be drawn twice, and no tile
//! may be drawn from a block that is not on the card.

use std::collections::{HashMap, HashSet, VecDeque};

use super::{Detail, PLACES, Part};
use crate::shared::blocks::Block;
use crate::shared::tiles::{Square, Tile};

/// The levels a tile can have.
const COARSEST: u8 = 6;

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, end: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        i32::try_from(self.0 % u64::try_from(end).unwrap()).unwrap()
    }

    fn one_in(&mut self, times: i32) -> bool {
        self.below(times) == 0
    }
}

/// The tiles of one level the game looks at, in whole metres of the car's
/// place. Four tiles to each side, out to whole groups of four.
fn window(level: u8, (x, z): (i32, i32)) -> impl Iterator<Item = Tile> {
    let width = 32 << level;
    let first = move |at: i32| (at - 4 * width).div_euclid(2 * width) * 2;
    let last = move |at: i32| -(-at - 4 * width).div_euclid(2 * width) * 2 - 1;
    (first(z)..=last(z)).flat_map(move |tile_z| {
        (first(x)..=last(x)).map(move |tile_x| Tile::new(level, tile_x, tile_z).unwrap())
    })
}

/// The tiles the game draws, from the finest level on. It asks about every
/// tile, draws it where it is there and nothing finer is drawn over it, and
/// takes the place of the coarser one over it as covered.
fn drawn(car: (i32, i32), mut there: impl FnMut(Tile) -> bool) -> Vec<Tile> {
    let mut drawn = Vec::new();
    let mut covered = HashSet::new();
    for level in 0..=COARSEST {
        for tile in window(level, car) {
            if there(tile) && covered.insert(tile) {
                drawn.push(tile);
            }
        }
        covered = covered.into_iter().filter_map(Tile::coarser).collect();
    }
    drawn
}

/// Every spot of the map around the car with how often it is drawn, as few
/// and large ones as tell it all.
fn cover(car: (i32, i32), drawn: &[Tile]) -> Vec<(Tile, u32)> {
    let mut over_drawn = HashSet::new();
    for &tile in drawn {
        let mut coarser = tile.coarser();
        while let Some(tile) = coarser.filter(|&tile| over_drawn.insert(tile)) {
            coarser = tile.coarser();
        }
    }
    let drawn: HashSet<Tile> = drawn.iter().copied().collect();
    let mut left: Vec<(Tile, u32)> = window(COARSEST, car).map(|tile| (tile, 0)).collect();
    let mut spots = Vec::new();
    while let Some((tile, times)) = left.pop() {
        let times = times + u32::from(drawn.contains(&tile));
        if over_drawn.contains(&tile) {
            left.extend(under(tile).map(|finer| (finer, times)));
        } else {
            spots.push((tile, times));
        }
    }
    spots
}

/// The four tiles of the level before that `tile` lies over.
fn under(tile: Tile) -> [Tile; 4] {
    let first = tile.finer().unwrap();
    let (x, z) = place_of(first);
    [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
        .map(|(x, z)| Tile::new(first.level(), x, z).unwrap())
}

/// A tile's place among those of its level, from the square it lies in and
/// its first texel there.
fn place_of(tile: Tile) -> (i32, i32) {
    let Square { x, z } = tile.square();
    let across = 64 >> tile.level();
    let border = 128 >> tile.level();
    let (texel_x, texel_z) = tile.first_texel();
    let place =
        |square: i32, texel: u32| square * across + i32::try_from((texel - border) / 64).unwrap();
    (place(x, texel_x), place(z, texel_z))
}

/// The blocks one tile reads, with a texel before its first corner and two
/// past its last.
fn read_by(tile: Tile) -> HashSet<Block> {
    let (x, z) = tile.first_texel();
    let ends = |texel: u32| [(texel - 1) / 128, (texel + 66) / 128];
    ends(z)
        .into_iter()
        .flat_map(|z| {
            ends(x).map(|x| Block {
                level: tile.level(),
                x,
                z,
            })
        })
        .collect()
}

/// The graphics card as the rules see it, a square's texture named by the
/// square.
#[derive(Default)]
struct Card {
    filled: HashMap<Part<Square>, usize>,
    reading: VecDeque<usize>,
}

/// Drives `frames` frames over the ground and holds every one against the
/// rules.
fn drive(places: usize, frames: usize, dice: &mut Dice) -> Detail<Square> {
    let mut detail = Detail::new(places);
    let mut card = Card::default();
    let mut loaded: HashMap<Square, u8> = HashMap::new();
    let mut car = (0, 0);
    for _ in 0..frames {
        car = if dice.one_in(40) {
            // a car reset, often to where four squares meet
            let near = |dice: &mut Dice| dice.below(4) * 2048 - 4096 + dice.below(600) - 300;
            (near(dice), near(dice))
        } else {
            (car.0 + dice.below(60) - 20, car.1 + dice.below(60) - 30)
        };
        for level in loaded.values_mut() {
            if dice.one_in(8) {
                *level = (*level - 1).max(2);
            } else if dice.one_in(200) {
                *level = 5;
            }
        }

        let tiles = drawn(car, |tile| {
            let square = tile.square();
            let loaded = *loaded.entry(square).or_insert(5);
            detail.ask(&square, tile, loaded)
        });
        for (spot, times) in cover(car, &tiles) {
            assert_eq!(times, 1, "{spot:?} with the car at {car:?}");
        }
        for tile in tiles {
            let square = tile.square();
            if tile.level() >= loaded[&square] {
                continue;
            }
            for block in read_by(tile) {
                let part = Part {
                    texture: square,
                    square,
                    block,
                };
                assert!(card.filled.contains_key(&part), "{tile:?} reads {part:?}");
            }
        }

        for _ in 0..dice.below(9) {
            let Some(place) = card.reading.pop_front() else {
                break;
            };
            let works = !dice.one_in(60);
            detail.arrive(place, |part| {
                if works {
                    assert!(
                        card.filled.values().all(|&taken| taken != place),
                        "place {place} is taken"
                    );
                    card.filled.insert(part.clone(), place);
                }
                works
            });
        }
        let change = detail.end_frame();
        for part in change.given_up {
            assert!(
                card.filled.remove(&part).is_some(),
                "{part:?} was not there"
            );
        }
        card.reading
            .extend(change.to_read.into_iter().map(|(place, _)| place));
        assert!(detail.in_use() <= places);
    }
    detail
}

#[test]
fn every_spot_of_ground_is_drawn_exactly_once() {
    let mut dice = Dice(0x2412_2026);
    for places in [PLACES, 90, 30] {
        for _ in 0..4 {
            drive(places, 300, &mut dice);
        }
    }
}

#[test]
fn the_ground_around_any_car_fits_the_mod_s_memory() {
    let mut dice = Dice(0x0BAD_CAFE);
    let mut most = 0;
    for _ in 0..1500 {
        let near = |dice: &mut Dice| dice.below(4) * 2048 - 4096 + dice.below(400) - 200;
        let car = if dice.one_in(3) {
            (dice.below(20_000) - 10_000, dice.below(20_000) - 10_000)
        } else {
            (near(&mut dice), near(&mut dice))
        };
        let mut detail = Detail::new(1000);
        for level in 0..2 {
            for tile in window(level, car) {
                detail.ask(&tile.square(), tile, 2);
            }
        }
        most = most.max(detail.end_frame().to_read.len());
    }
    assert!(most > 100, "only {most} at once");
    assert!(most <= 164, "{most} at once");
    assert!(most <= PLACES);
}

#[test]
fn a_parked_car_soon_has_the_finest_ground_everywhere_around_it() {
    let mut detail = Detail::new(PLACES);
    for car in [(0, 0), (1000, -300), (2040, 4100)] {
        for _ in 0..6 {
            for tile in drawn(car, |tile| detail.ask(&tile.square(), tile, 2)) {
                assert!(tile.level() < 7);
            }
            for (place, _) in detail.end_frame().to_read {
                detail.arrive(place, |_| true);
            }
        }
        let tiles = drawn(car, |tile| detail.ask(&tile.square(), tile, 2));
        let finest = tiles.iter().filter(|tile| tile.level() == 0).count();
        assert_eq!(finest, window(0, car).count(), "{car:?}");
        assert!(!detail.is_crowded());
    }
}
