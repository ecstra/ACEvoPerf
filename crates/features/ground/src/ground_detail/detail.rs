//! Which blocks of the ground's finest heights are on the graphics card, and
//! what the game hears when it asks whether a tile's detail is there.
//!
//! The game draws a coarser tile only where none of the four finer ones it
//! lies over is drawn. So the four always get the same answer, and a yes
//! needs the level above to be there too. Anything else leaves a hole.

use std::collections::HashMap;
use std::hash::Hash;

use crate::shared::blocks::{self, Block, LEVELS_IN_BLOCKS};
use crate::shared::tiles::{Square, Tile};

/// The blocks the mod's memory has room for, 64 KB each. The most the ground
/// around a car reads is 164.
pub const PLACES: usize = 200;

/// The frames a block stays where it is after it was last asked for.
const KEPT: u64 = 4;

/// The frames without a single question after which every block is given
/// back, since the player has left the ground.
const QUIET: u64 = 3600;

/// The failures in a row after which the game loads its ground by itself.
const FAILURES: u32 = 3;

/// A block of one square's heights. `T` is the hold on the texture it
/// belongs in, which keeps the texture alive.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Part<T> {
    pub texture: T,
    pub square: Square,
    pub block: Block,
}

/// What a place in the mod's memory holds.
#[derive(Debug)]
enum Place<T> {
    Free,
    /// Its part is being read from the disk. The number is the frame it was
    /// last asked for.
    Reading(Part<T>, u64),
    /// Its part is on the graphics card.
    Ready(Part<T>, u64),
    /// What is being read for it is of no use any more.
    Forgotten,
}

/// What a frame's questions change.
#[derive(Debug, PartialEq, Eq)]
pub struct Change<T> {
    /// The parts that leave the graphics card now.
    pub given_up: Vec<Part<T>>,
    /// The parts to read, each with the place it gets.
    pub to_read: Vec<(usize, Part<T>)>,
}

/// The blocks on the graphics card and on their way to it.
#[derive(Debug)]
pub struct Detail<T> {
    places: Vec<Place<T>>,
    /// The place of each part that has one.
    at: HashMap<Part<T>, usize>,
    /// This frame's answers by the coarser tile, so its four finer ones
    /// always hear the same.
    answers: HashMap<Tile, bool>,
    /// The parts asked for in this frame that have no place, in the order
    /// they were asked for.
    missing: Vec<Part<T>>,
    frame: u64,
    last_asked: u64,
    /// The failures since a block last landed.
    failures: u32,
    aside: bool,
    crowded: bool,
}

impl<T: Clone + Eq + Hash> Detail<T> {
    pub fn new(places: usize) -> Detail<T> {
        Detail {
            places: std::iter::repeat_with(|| Place::Free)
                .take(places)
                .collect(),
            at: HashMap::new(),
            answers: HashMap::new(),
            missing: Vec::new(),
            frame: 0,
            last_asked: 0,
            failures: 0,
            aside: false,
            crowded: false,
        }
    }

    /// Whether the detail of `tile` is there. `loaded` is the finest level
    /// the game itself has loaded for the square whose heights `texture`
    /// holds.
    pub fn ask(&mut self, texture: &T, tile: Tile, loaded: u8) -> bool {
        if tile.level() >= loaded {
            return true;
        }
        let Some(coarser) = tile
            .coarser()
            .filter(|_| tile.level() < LEVELS_IN_BLOCKS && !self.stands_aside())
        else {
            return false;
        };
        self.last_asked = self.frame;
        if let Some(&answer) = self.answers.get(&coarser) {
            return answer;
        }
        // asked for first, so the level above also comes in first
        let mut there = self.ask(texture, coarser, loaded);
        for block in blocks::under(coarser) {
            there &= self.need(Part {
                texture: texture.clone(),
                square: tile.square(),
                block,
            });
        }
        self.answers.insert(coarser, there);
        there
    }

    /// Notes that a tile near the car reads `part`, and says whether it is
    /// on the card.
    fn need(&mut self, part: Part<T>) -> bool {
        let place = self.at.get(&part).and_then(|&at| self.places.get_mut(at));
        match place {
            Some(Place::Ready(_, asked)) => {
                *asked = self.frame;
                true
            }
            Some(Place::Reading(_, asked)) => {
                *asked = self.frame;
                false
            }
            Some(Place::Free | Place::Forgotten) | None => {
                if !self.missing.contains(&part) {
                    self.missing.push(part);
                }
                false
            }
        }
    }

    /// The frame is over and its lists are on their way to the card. Gives
    /// what to take off the card and what to read for the next ones.
    pub fn end_frame(&mut self) -> Change<T> {
        let mut change = Change {
            given_up: Vec::new(),
            to_read: Vec::new(),
        };
        if self.stands_aside() || self.frame - self.last_asked >= QUIET {
            change.given_up = self.give_up_all();
        }
        self.crowded = false;
        for part in std::mem::take(&mut self.missing) {
            let Some(at) = self.room() else {
                self.crowded = true;
                break;
            };
            let Some(place) = self.places.get_mut(at) else {
                break;
            };
            let before = std::mem::replace(place, Place::Reading(part.clone(), self.frame));
            if let Place::Ready(old, _) = before {
                self.at.remove(&old);
                change.given_up.push(old);
            }
            self.at.insert(part.clone(), at);
            change.to_read.push((at, part));
        }
        self.answers.clear();
        self.frame += 1;
        change
    }

    /// A place a new part can have, a free one or else the one whose part
    /// was not asked for the longest.
    fn room(&self) -> Option<usize> {
        let free = |place: &Place<T>| matches!(place, Place::Free);
        self.places.iter().position(free).or_else(|| {
            let unused = self.places.iter().enumerate().filter_map(|(at, place)| {
                let Place::Ready(_, asked) = place else {
                    return None;
                };
                (asked + KEPT <= self.frame).then_some((asked, at))
            });
            unused.min().map(|(_, at)| at)
        })
    }

    /// The part `place` waits for, where it still does.
    pub fn awaited(&self, place: usize) -> Option<&Part<T>> {
        match self.places.get(place)? {
            Place::Reading(part, _) => Some(part),
            Place::Free | Place::Ready(..) | Place::Forgotten => None,
        }
    }

    /// The reading for `place` is over. `fill` puts the part on the card and
    /// says whether that worked, and is not called where nobody needs the
    /// part any more.
    pub fn arrive(&mut self, place: usize, fill: impl FnOnce(&Part<T>) -> bool) {
        let Some(place) = self.places.get_mut(place) else {
            return;
        };
        match std::mem::replace(place, Place::Free) {
            Place::Reading(part, asked) => {
                if fill(&part) {
                    *place = Place::Ready(part, asked);
                    self.failures = 0;
                } else {
                    self.at.remove(&part);
                    self.failures += 1;
                    self.aside |= self.failures >= FAILURES;
                }
            }
            ready @ Place::Ready(..) => *place = ready,
            Place::Free | Place::Forgotten => {}
        }
    }

    /// Gives up every part, and gives those that were on the card.
    pub fn give_up_all(&mut self) -> Vec<Part<T>> {
        self.at.clear();
        let mut given_up = Vec::new();
        for place in &mut self.places {
            let next = match place {
                Place::Reading(..) | Place::Forgotten => Place::Forgotten,
                Place::Free | Place::Ready(..) => Place::Free,
            };
            if let Place::Ready(part, _) = std::mem::replace(place, next) {
                given_up.push(part);
            }
        }
        given_up
    }

    /// The parts on the card and on their way to it.
    pub fn in_use(&self) -> usize {
        self.at.len()
    }

    /// Whether the last frame asked for a part that got no place.
    pub fn is_crowded(&self) -> bool {
        self.crowded
    }

    /// Leaves the ground to the game for good.
    pub fn step_aside(&mut self) {
        self.aside = true;
    }

    /// Whether so much went wrong that the game loads its ground by itself.
    pub fn stands_aside(&self) -> bool {
        self.aside
    }
}

#[cfg(test)]
mod cover;

#[cfg(test)]
mod tests {
    use super::*;

    const HEIGHTS: &str = "heights";

    /// The finest level the game loads by itself.
    const GAMES: u8 = 2;

    fn tile(level: u8, x: i32, z: i32) -> Tile {
        Tile::new(level, x, z).unwrap()
    }

    /// The four tiles `coarser` lies over.
    fn four(coarser: Tile) -> [Tile; 4] {
        let level = coarser.level() - 1;
        let (x, z) = (0..16)
            .flat_map(|x| (0..16).map(move |z| (x, z)))
            .find(|&(x, z)| Tile::new(level, x, z).unwrap().coarser() == Some(coarser))
            .unwrap();
        [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)].map(|(x, z)| tile(level, x, z))
    }

    /// Asks about the four tiles under `coarser` and gives the one answer.
    fn ask(detail: &mut Detail<&'static str>, coarser: Tile) -> bool {
        let answers = four(coarser).map(|tile| detail.ask(&HEIGHTS, tile, GAMES));
        assert!(answers.iter().all(|&answer| answer == answers[0]));
        answers[0]
    }

    fn numbers(parts: &[(usize, Part<&str>)]) -> Vec<u32> {
        parts.iter().map(|(_, part)| part.block.number()).collect()
    }

    /// Ends the frame and has everything it asks for arrive at once.
    fn load(detail: &mut Detail<&'static str>) -> Change<&'static str> {
        let change = detail.end_frame();
        for (place, _) in &change.to_read {
            detail.arrive(*place, |_| true);
        }
        change
    }

    /// The blocks the four tiles at this place read of the finest level and
    /// the ones of the level above, by hand.
    const FINEST: [u32; 9] = [0, 1, 2, 34, 35, 36, 68, 69, 70];
    const ABOVE: [u32; 4] = [1156, 1157, 1173, 1174];

    #[test]
    fn a_tile_is_there_once_every_block_of_its_four_and_of_the_level_above_is() {
        let mut detail = Detail::new(20);
        let corner = tile(1, 0, 0);
        assert!(!ask(&mut detail, corner));
        let change = detail.end_frame();
        assert_eq!(change.given_up, []);
        // the coarser blocks come in first
        assert_eq!(numbers(&change.to_read), [&ABOVE[..], &FINEST[..]].concat());
        assert_eq!(detail.in_use(), 13);
        for (_, part) in &change.to_read {
            assert_eq!(part.texture, HEIGHTS);
            assert_eq!(part.square, Square { x: 0, z: 0 });
        }

        for (place, part) in &change.to_read[..4] {
            assert!(!ask(&mut detail, tile(2, 0, 0)));
            detail.arrive(*place, |filled| {
                assert_eq!(filled, part);
                true
            });
            assert_eq!(detail.end_frame().to_read, []);
        }
        assert!(ask(&mut detail, tile(2, 0, 0)));
        for (place, _) in &change.to_read[4..] {
            assert!(!ask(&mut detail, corner));
            detail.end_frame();
            detail.arrive(*place, |_| true);
        }
        assert!(ask(&mut detail, corner));
        assert_eq!(detail.end_frame().to_read, []);
        assert_eq!(detail.in_use(), 13);
    }

    #[test]
    fn finer_ground_waits_for_the_level_above_it() {
        let mut detail = Detail::new(20);
        ask(&mut detail, tile(1, 0, 0));
        let change = detail.end_frame();
        // everything but one block of the level above
        for (place, _) in &change.to_read[1..] {
            detail.arrive(*place, |_| true);
        }
        assert!(!ask(&mut detail, tile(1, 0, 0)));
        detail.end_frame();
        detail.arrive(change.to_read[0].0, |_| true);
        assert!(ask(&mut detail, tile(1, 0, 0)));
    }

    #[test]
    fn nothing_is_there_until_the_game_has_loaded_its_own_levels() {
        let mut detail = Detail::new(20);
        for _ in 0..2 {
            assert!(!detail.ask(&HEIGHTS, tile(0, 0, 0), 3));
            assert!(!detail.ask(&HEIGHTS, tile(1, 0, 0), 3));
            load(&mut detail);
        }
        assert!(detail.ask(&HEIGHTS, tile(1, 0, 0), 2));
        assert!(detail.ask(&HEIGHTS, tile(0, 0, 0), 2));
    }

    #[test]
    fn what_the_game_has_loaded_is_there_and_takes_no_place() {
        let mut detail = Detail::new(20);
        // the finest level loaded, the tile's level, whether it is there
        for (loaded, level, there) in [
            (0, 0, true),
            (0, 6, true),
            (1, 1, true),
            (2, 2, true),
            (2, 3, true),
            (3, 2, false),
            (5, 4, false),
        ] {
            assert_eq!(
                detail.ask(&HEIGHTS, tile(level, 0, 0), loaded),
                there,
                "{loaded} {level}"
            );
        }
        assert_eq!(detail.end_frame().to_read, []);

        // with the level above from the game only the finest blocks are missing
        assert!(!detail.ask(&HEIGHTS, tile(0, 0, 0), 1));
        assert_eq!(numbers(&load(&mut detail).to_read), FINEST);
        assert!(detail.ask(&HEIGHTS, tile(0, 0, 0), 1));
    }

    #[test]
    fn an_answer_holds_for_the_whole_frame() {
        let mut detail = Detail::new(20);
        let [first, second, ..] = four(tile(2, 0, 0));
        detail.ask(&HEIGHTS, first, 3);
        load(&mut detail);
        assert!(!detail.ask(&HEIGHTS, first, 3));
        // the game's own level came in between two questions
        assert!(!detail.ask(&HEIGHTS, second, 2));
        detail.end_frame();
        assert!(detail.ask(&HEIGHTS, second, 2));
    }

    #[test]
    fn two_textures_never_share_a_block() {
        let mut detail = Detail::new(20);
        detail.ask(&"old", tile(1, 0, 0), GAMES);
        load(&mut detail);
        assert!(detail.ask(&"old", tile(1, 0, 0), GAMES));
        detail.end_frame();
        // the game made the square's texture anew
        assert!(!detail.ask(&"new", tile(1, 0, 0), GAMES));
        assert_eq!(numbers(&detail.end_frame().to_read), ABOVE);
    }

    #[test]
    fn the_blocks_unused_the_longest_give_way() {
        // room for three times four blocks that share none
        let mut detail = Detail::new(12);
        let [first, second, third, new] = [0, 2, 4, 6].map(|x| tile(2, x, 0));
        for coarser in [second, first, third, first] {
            ask(&mut detail, coarser);
            load(&mut detail);
        }
        for _ in 0..KEPT {
            ask(&mut detail, third);
            detail.end_frame();
        }
        ask(&mut detail, new);
        let change = load(&mut detail);
        let given_up: Vec<u32> = change
            .given_up
            .iter()
            .map(|part| part.block.number())
            .collect();
        let seconds: Vec<u32> = blocks::under(second).map(Block::number).collect();
        assert_eq!(given_up, seconds);
        assert!(!detail.is_crowded());
        assert_eq!(detail.in_use(), 12);
        for coarser in [new, first, third] {
            assert!(ask(&mut detail, coarser));
        }
        assert!(!ask(&mut detail, second));
    }

    #[test]
    fn a_block_asked_for_a_moment_ago_keeps_its_place() {
        let mut detail = Detail::new(4);
        let [old, new] = [0, 2].map(|x| tile(2, x, 0));
        ask(&mut detail, old);
        load(&mut detail);
        assert!(!detail.is_crowded());
        // the frame it was last asked in is not among the ones it is kept for
        for _ in 1..KEPT {
            ask(&mut detail, new);
            let change = detail.end_frame();
            assert_eq!((change.given_up.len(), change.to_read.len()), (0, 0));
            assert!(detail.is_crowded());
        }
        ask(&mut detail, new);
        let change = load(&mut detail);
        assert_eq!((change.given_up.len(), change.to_read.len()), (4, 4));
        assert!(ask(&mut detail, new));
    }

    #[test]
    fn where_too_much_is_asked_for_the_first_keep_their_places() {
        let mut detail = Detail::new(6);
        let [first, second] = [0, 2].map(|x| tile(2, x, 0));
        for _ in 0..10 {
            ask(&mut detail, first);
            ask(&mut detail, second);
            let change = load(&mut detail);
            assert_eq!(change.given_up, []);
        }
        assert!(detail.is_crowded());
        assert_eq!(detail.in_use(), 6);
        assert!(ask(&mut detail, first));
        assert!(!ask(&mut detail, second));
    }

    #[test]
    fn a_block_that_failed_is_asked_for_again() {
        let mut detail = Detail::new(4);
        ask(&mut detail, tile(2, 0, 0));
        let change = detail.end_frame();
        for (at, (place, _)) in change.to_read.iter().enumerate() {
            detail.arrive(*place, |_| at != 2);
        }
        assert_eq!(detail.in_use(), 3);
        assert!(!ask(&mut detail, tile(2, 0, 0)));
        assert_eq!(numbers(&load(&mut detail).to_read), ABOVE[2..3]);
        assert!(ask(&mut detail, tile(2, 0, 0)));
        assert!(!detail.stands_aside());
    }

    #[test]
    fn three_failures_in_a_row_hand_the_ground_back_to_the_game() {
        let mut detail = Detail::new(20);
        ask(&mut detail, tile(2, 0, 0));
        load(&mut detail);
        let given = ask(&mut detail, tile(1, 0, 0));
        assert!(!given);
        let change = detail.end_frame();
        let worked = [false, false, true, false, false];
        for ((place, _), worked) in change.to_read.iter().zip(worked) {
            detail.arrive(*place, |_| worked);
            assert!(!detail.stands_aside());
        }
        detail.arrive(change.to_read[5].0, |_| false);
        assert!(detail.stands_aside());

        // nothing is there any more, and nothing is asked for
        assert!(!ask(&mut detail, tile(2, 0, 0)));
        let change = detail.end_frame();
        assert_eq!((change.given_up.len(), change.to_read.len()), (5, 0));
        for _ in 0..3 {
            assert!(!ask(&mut detail, tile(1, 0, 0)));
            assert_eq!(
                detail.end_frame(),
                Change {
                    given_up: Vec::new(),
                    to_read: Vec::new()
                }
            );
        }
        assert_eq!(detail.in_use(), 0);
        // what the game loads by itself counts as always
        assert!(detail.ask(&HEIGHTS, tile(0, 0, 0), 0));
        // a late block changes nothing
        detail.arrive(8, |_| panic!("nobody needs it"));
        assert!(detail.stands_aside());
    }

    #[test]
    fn everything_is_given_back_once_the_ground_is_left() {
        let mut detail = Detail::new(8);
        ask(&mut detail, tile(2, 0, 0));
        load(&mut detail);
        ask(&mut detail, tile(2, 0, 0));
        for _ in 0..QUIET {
            assert_eq!(detail.end_frame().given_up, []);
        }
        assert_eq!(detail.end_frame().given_up.len(), 4);
        assert_eq!(detail.in_use(), 0);
        // and it all comes back with the player
        ask(&mut detail, tile(2, 0, 0));
        assert_eq!(numbers(&load(&mut detail).to_read), ABOVE);
        assert!(ask(&mut detail, tile(2, 0, 0)));
    }

    #[test]
    fn a_place_given_up_while_it_is_read_for_is_free_once_the_reading_is_over() {
        let mut detail = Detail::new(4);
        ask(&mut detail, tile(2, 0, 0));
        let change = detail.end_frame();
        detail.arrive(change.to_read[0].0, |_| true);
        assert_eq!(
            detail.give_up_all(),
            [change.to_read[0].1.clone()],
            "only what was on the card"
        );
        assert_eq!(detail.in_use(), 0);

        // three places still wait for what was asked for before
        ask(&mut detail, tile(2, 2, 0));
        assert_eq!(detail.end_frame().to_read.len(), 1);
        for (place, _) in &change.to_read[1..] {
            detail.arrive(*place, |_| panic!("nobody needs it"));
        }
        ask(&mut detail, tile(2, 2, 0));
        assert_eq!(detail.end_frame().to_read.len(), 3);
        assert!(!detail.stands_aside());
    }

    #[test]
    fn a_part_is_awaited_from_the_reading_to_the_arrival() {
        let mut detail = Detail::new(4);
        ask(&mut detail, tile(2, 0, 0));
        assert_eq!(detail.awaited(0), None);
        let change = detail.end_frame();
        for (place, part) in &change.to_read {
            assert_eq!(detail.awaited(*place), Some(part));
        }
        detail.arrive(0, |_| true);
        detail.arrive(1, |_| false);
        assert_eq!([0, 1, 9].map(|place| detail.awaited(place)), [None; 3]);
        assert!(detail.awaited(2).is_some());
        detail.give_up_all();
        assert_eq!(detail.awaited(2), None);
    }

    #[test]
    fn a_block_that_lands_after_the_last_failure_does_not_call_the_mod_back() {
        let mut detail = Detail::new(4);
        ask(&mut detail, tile(2, 0, 0));
        let change = detail.end_frame();
        for (place, _) in &change.to_read[..3] {
            detail.arrive(*place, |_| false);
        }
        assert!(detail.stands_aside());
        detail.arrive(change.to_read[3].0, |_| true);
        assert!(detail.stands_aside());
        detail.end_frame();
        assert_eq!(detail.in_use(), 0);
        assert!(!ask(&mut detail, tile(2, 0, 0)));
        assert_eq!(detail.end_frame().to_read, []);
    }

    #[test]
    fn stepping_aside_gives_everything_up() {
        let mut detail = Detail::new(4);
        ask(&mut detail, tile(2, 0, 0));
        load(&mut detail);
        detail.step_aside();
        assert!(detail.stands_aside());
        assert!(!ask(&mut detail, tile(2, 0, 0)));
        assert_eq!(detail.end_frame().given_up.len(), 4);
        assert_eq!(detail.in_use(), 0);
    }

    #[test]
    fn an_arrival_nobody_waits_for_changes_nothing() {
        let mut detail = Detail::new(4);
        for place in [0, 3, 4, usize::MAX] {
            detail.arrive(place, |_| panic!("nothing was asked for"));
        }
        ask(&mut detail, tile(2, 0, 0));
        load(&mut detail);
        detail.arrive(0, |_| panic!("it is there already"));
        assert!(ask(&mut detail, tile(2, 0, 0)));
    }
}
