//! Brings the blocks of the ground near the car from the disk to the
//! graphics card. A thread of the mod's own reads them, and between two
//! frames the ones that arrived go on the card, a few at a time.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::mpsc::{Receiver, SyncSender};
use std::time::{Duration, Instant};

use super::detail::{Detail, Part};
use crate::shared::blocks::Block;
use crate::shared::tiles::{Square, Tile};

/// The frames in a row some block finds no place before the log says so. A
/// car reset asks for new blocks before the old ones may go, which takes a
/// few.
const CROWDED: u32 = 60;

/// How long a block may be on its way before the log says so. The slowest
/// one in the measured drives took a third of a second.
pub const LATE: Duration = Duration::from_secs(5);

/// A block to read, for a place on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub place: usize,
    pub square: Square,
    pub block: Block,
}

/// What came of reading it, its bytes or why there are none.
#[derive(Debug)]
pub struct Arrival {
    pub place: usize,
    pub bytes: Result<Vec<u8>, String>,
}

/// A block for the card, with the place in the mod's memory it goes to.
pub struct Landing<'a, T> {
    pub place: usize,
    pub part: &'a Part<T>,
    pub bytes: &'a [u8],
}

/// Where the blocks go.
pub trait Card<T> {
    /// How many blocks it takes now.
    fn room(&mut self) -> usize;

    /// Puts all of these on the card for the next frame, or says why not.
    fn land(&mut self, blocks: &[Landing<'_, T>]) -> Result<(), String>;
}

/// What is worth a line in the log.
#[derive(Debug, PartialEq, Eq)]
pub enum Note {
    /// The first block is on the card.
    Begins,
    /// More ground is asked for than there are places.
    Crowded,
    /// This many blocks have been on their way for longer than `LATE`.
    Late(usize),
    /// The game loads its ground by itself from now on, and why.
    StepsAside(String),
}

/// The blocks near the car, and the session's totals.
pub struct Nearby<T> {
    detail: Detail<T>,
    to_read: SyncSender<Wanted>,
    arrived: Receiver<Arrival>,
    /// When the block each place waits for was asked for.
    asked_at: HashMap<usize, Instant>,
    /// How often the game had made its texture pool when last heard of.
    pools: u64,
    /// What went wrong last.
    trouble: String,
    told_aside: bool,
    told_crowded: bool,
    told_late: bool,
    crowded_frames: u32,
    landed: u64,
    most: usize,
    slowest: Duration,
}

impl<T: Clone + Eq + Hash> Nearby<T> {
    /// Keeps up to `places` blocks. What `to_read` takes is read and comes
    /// back through `arrived`.
    pub fn new(places: usize, to_read: SyncSender<Wanted>, arrived: Receiver<Arrival>) -> Self {
        Nearby {
            detail: Detail::new(places),
            to_read,
            arrived,
            asked_at: HashMap::new(),
            pools: 0,
            trouble: String::new(),
            told_aside: false,
            told_crowded: false,
            told_late: false,
            crowded_frames: 0,
            landed: 0,
            most: 0,
            slowest: Duration::ZERO,
        }
    }

    /// Whether the detail of `tile` is there, as in [`Detail::ask`].
    pub fn ask(&mut self, heights: &T, tile: Tile, loaded: u8) -> bool {
        self.detail.ask(heights, tile, loaded)
    }

    /// The frame is over. Puts what arrived on the card, where there is one,
    /// and has the next blocks read.
    pub fn end_frame(&mut self, now: Instant, card: Option<&mut impl Card<T>>) -> Vec<Note> {
        let mut notes = Vec::new();
        match card {
            Some(card) => {
                if self.land(now, card) {
                    notes.push(Note::Begins);
                }
            }
            // whatever still comes was asked for before everything was given up
            None if self.is_empty() => {
                for arrival in self.arrived.try_iter() {
                    self.detail.arrive(arrival.place, |_| false);
                }
            }
            None => {}
        }
        for (place, part) in self.detail.end_frame().to_read {
            self.asked_at.insert(place, now);
            let Part { square, block, .. } = part;
            let wanted = Wanted {
                place,
                square,
                block,
            };
            // there is room for one block a place, so only a thread that is gone takes none
            if self.to_read.try_send(wanted).is_err() {
                self.step_aside("the thread that reads the ground is gone".to_owned());
                break;
            }
        }
        self.most = self.most.max(self.detail.in_use());
        self.crowded_frames = if self.detail.is_crowded() {
            self.crowded_frames.saturating_add(1)
        } else {
            0
        };
        if self.crowded_frames == CROWDED && !self.told_crowded {
            self.told_crowded = true;
            notes.push(Note::Crowded);
        }
        if !self.told_late {
            let late = self.late(now);
            self.told_late = late > 0;
            notes.extend(self.told_late.then_some(Note::Late(late)));
        }
        if self.stands_aside() && !self.told_aside {
            self.told_aside = true;
            notes.push(Note::StepsAside(self.trouble.clone()));
        }
        notes
    }

    /// Puts as much on the card as it takes, and says whether that was the
    /// first of all.
    fn land(&mut self, now: Instant, card: &mut impl Card<T>) -> bool {
        let arrivals: Vec<Arrival> = self.arrived.try_iter().take(card.room()).collect();
        let blocks: Vec<Landing<'_, T>> = arrivals
            .iter()
            .filter_map(|arrival| {
                Some(Landing {
                    place: arrival.place,
                    part: self.detail.awaited(arrival.place)?,
                    bytes: arrival.bytes.as_deref().ok()?,
                })
            })
            .collect();
        let landed = if blocks.is_empty() {
            Ok(())
        } else {
            card.land(&blocks)
        };
        let before = self.landed;
        for Arrival { place, bytes } in arrivals {
            let worked = bytes.map(drop).and_then(|()| landed.clone());
            self.detail.arrive(place, |_| {
                match &worked {
                    Ok(()) => {
                        self.landed += 1;
                        let asked_at = self.asked_at.get(&place).copied().unwrap_or(now);
                        self.slowest = self.slowest.max(now.saturating_duration_since(asked_at));
                    }
                    Err(why) => self.trouble.clone_from(why),
                }
                worked.is_ok()
            });
        }
        before == 0 && self.landed > 0
    }

    /// How many blocks have been on their way for too long.
    fn late(&self, now: Instant) -> usize {
        let waits = |place: usize| self.detail.awaited(place).is_some();
        self.asked_at
            .iter()
            .filter(|&(&place, &asked_at)| {
                now.saturating_duration_since(asked_at) >= LATE && waits(place)
            })
            .count()
    }

    /// Whether nothing is on the card or on its way there.
    pub fn is_empty(&self) -> bool {
        self.detail.in_use() == 0
    }

    /// The card is gone, and every block with it.
    pub fn forget(&mut self) {
        self.detail.give_up_all();
    }

    /// Hears how often the game has made its texture pool so far. A new one
    /// has taken every block off its texture. Answers whether there were any,
    /// which now come in again.
    pub fn pool_made(&mut self, times: u64) -> bool {
        if std::mem::replace(&mut self.pools, times) == times || self.is_empty() {
            return false;
        }
        self.forget();
        true
    }

    /// Leaves the ground to the game for good.
    pub fn step_aside(&mut self, why: String) {
        self.trouble = why;
        self.detail.step_aside();
    }

    /// Whether the game loads its ground by itself.
    pub fn stands_aside(&self) -> bool {
        self.detail.stands_aside()
    }

    /// The line for the log's summary at the end of a session.
    pub fn summary(&self) -> String {
        let brought = match self.landed {
            0 => "no ground came in by block, which only free roam has".to_owned(),
            landed => format!(
                "brought in {landed} blocks of the ground near the car, {} at once at the most, the slowest in {} ms",
                self.most,
                self.slowest.as_millis()
            ),
        };
        if self.stands_aside() {
            format!("{brought}, then left the ground to the game")
        } else {
            brought
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    const HEIGHTS: &str = "heights";

    /// The four tiles whose level the game leaves to the mod, and the
    /// numbers of the blocks they read.
    fn tile() -> Tile {
        Tile::new(1, 0, 0).unwrap()
    }
    const BLOCKS: [u32; 4] = [1156, 1157, 1173, 1174];

    /// A card that keeps what it is given.
    struct Kept {
        room: usize,
        works: bool,
        blocks: Vec<(usize, u32, Vec<u8>)>,
        calls: usize,
    }

    impl Kept {
        fn new(room: usize) -> Kept {
            Kept {
                room,
                works: true,
                blocks: Vec::new(),
                calls: 0,
            }
        }
    }

    impl Card<&'static str> for Kept {
        fn room(&mut self) -> usize {
            self.room
        }

        fn land(&mut self, blocks: &[Landing<'_, &'static str>]) -> Result<(), String> {
            assert!(!blocks.is_empty() && blocks.len() <= self.room);
            self.calls += 1;
            if !self.works {
                return Err("Direct3D failed at Close".to_owned());
            }
            for landing in blocks {
                assert_eq!(landing.part.texture, HEIGHTS);
                self.blocks.push((
                    landing.place,
                    landing.part.block.number(),
                    landing.bytes.to_vec(),
                ));
            }
            Ok(())
        }
    }

    /// The disk's side, played by the test.
    struct Disk {
        wanted: Receiver<Wanted>,
        arrived: SyncSender<Arrival>,
    }

    impl Disk {
        /// Reads everything asked for so far, each block's bytes being its
        /// number.
        fn read(&self) -> Vec<Wanted> {
            let wanted: Vec<Wanted> = self.wanted.try_iter().collect();
            for wanted in &wanted {
                let bytes = wanted.block.number().to_le_bytes().to_vec();
                self.answer(wanted.place, Ok(bytes));
            }
            wanted
        }

        fn answer(&self, place: usize, bytes: Result<Vec<u8>, String>) {
            self.arrived.send(Arrival { place, bytes }).unwrap();
        }
    }

    fn nearby(places: usize) -> (Nearby<&'static str>, Disk) {
        let (to_read, wanted) = mpsc::sync_channel(places);
        let (arrived, arrivals) = mpsc::sync_channel(places);
        (
            Nearby::new(places, to_read, arrivals),
            Disk { wanted, arrived },
        )
    }

    fn frame(nearby: &mut Nearby<&'static str>, card: &mut Kept) -> (bool, Vec<Note>) {
        let there = nearby.ask(&HEIGHTS, tile(), 2);
        (there, nearby.end_frame(Instant::now(), Some(card)))
    }

    #[test]
    fn blocks_go_from_the_disk_to_the_card_as_there_is_room() {
        let (mut nearby, disk) = nearby(8);
        let mut card = Kept::new(3);
        assert!(nearby.is_empty());
        assert_eq!(frame(&mut nearby, &mut card), (false, vec![]));
        assert!(!nearby.is_empty());
        let read = disk.read();
        let numbers: Vec<u32> = read.iter().map(|wanted| wanted.block.number()).collect();
        assert_eq!(numbers, BLOCKS);
        assert!(
            read.iter()
                .all(|wanted| wanted.square == Square { x: 0, z: 0 })
        );

        assert_eq!(frame(&mut nearby, &mut card), (false, vec![Note::Begins]));
        assert_eq!(card.blocks.len(), 3);
        assert_eq!(frame(&mut nearby, &mut card), (false, vec![]));
        assert_eq!(frame(&mut nearby, &mut card), (true, vec![]));
        let expected: Vec<(usize, u32, Vec<u8>)> = read
            .iter()
            .map(|wanted| (wanted.place, wanted.block.number()))
            .map(|(place, number)| (place, number, number.to_le_bytes().to_vec()))
            .collect();
        assert_eq!(card.blocks, expected);
        assert_eq!(card.calls, 2);
        assert_eq!(disk.read(), []);
    }

    #[test]
    fn blocks_wait_while_the_card_has_no_room_or_there_is_none() {
        let (mut nearby, disk) = nearby(8);
        let mut card = Kept::new(0);
        frame(&mut nearby, &mut card);
        disk.read();
        for _ in 0..5 {
            assert_eq!(frame(&mut nearby, &mut card), (false, vec![]));
            nearby.ask(&HEIGHTS, tile(), 2);
            assert_eq!(nearby.end_frame(Instant::now(), None::<&mut Kept>), []);
        }
        card.room = 8;
        assert_eq!(frame(&mut nearby, &mut card).1, [Note::Begins]);
        assert!(frame(&mut nearby, &mut card).0);
    }

    #[test]
    #[expect(
        clippy::similar_names,
        reason = "nearly is a time and nearby the blocks"
    )]
    fn blocks_that_take_too_long_are_told_once() {
        let (mut nearby, disk) = nearby(8);
        let start = Instant::now();
        let mut card = Kept::new(8);
        let mut at = |nearby: &mut Nearby<&'static str>, passed: Duration| {
            nearby.ask(&HEIGHTS, tile(), 2);
            nearby.end_frame(start + passed, Some(&mut card))
        };
        assert_eq!(at(&mut nearby, Duration::ZERO), []);
        let wanted: Vec<Wanted> = disk.wanted.try_iter().collect();
        disk.answer(wanted[0].place, Ok(vec![1]));
        let nearly = LATE.saturating_sub(Duration::from_millis(1));
        assert_eq!(at(&mut nearby, nearly), [Note::Begins]);
        // one of the four is there
        assert_eq!(at(&mut nearby, LATE), [Note::Late(3)]);
        assert_eq!(at(&mut nearby, LATE * 2), []);
    }

    #[test]
    fn a_block_the_disk_failed_on_is_read_again() {
        let (mut nearby, disk) = nearby(8);
        let mut card = Kept::new(8);
        frame(&mut nearby, &mut card);
        let wanted: Vec<Wanted> = disk.wanted.try_iter().collect();
        disk.answer(wanted[0].place, Err("it was not there".to_owned()));
        for wanted in &wanted[1..] {
            disk.answer(wanted.place, Ok(vec![1]));
        }
        assert_eq!(frame(&mut nearby, &mut card).1, [Note::Begins]);
        assert_eq!(card.blocks.len(), 3);
        frame(&mut nearby, &mut card);
        let again = disk.read();
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].block, wanted[0].block);
        frame(&mut nearby, &mut card);
        assert!(frame(&mut nearby, &mut card).0);
        assert!(!nearby.stands_aside());
    }

    #[test]
    fn three_failures_of_the_disk_leave_the_ground_to_the_game() {
        let (mut nearby, disk) = nearby(8);
        let mut card = Kept::new(8);
        frame(&mut nearby, &mut card);
        let wanted: Vec<Wanted> = disk.wanted.try_iter().collect();
        for wanted in &wanted[..3] {
            disk.answer(wanted.place, Err("the disk is gone".to_owned()));
        }
        let (there, notes) = frame(&mut nearby, &mut card);
        assert!(!there);
        assert_eq!(notes, [Note::StepsAside("the disk is gone".to_owned())]);
        assert!(nearby.stands_aside() && nearby.is_empty());
        assert_eq!(card.calls, 0);
        for _ in 0..3 {
            assert_eq!(frame(&mut nearby, &mut card), (false, vec![]));
        }
        assert_eq!(disk.read(), []);
    }

    #[test]
    fn a_card_that_takes_nothing_leaves_the_ground_to_the_game() {
        let (mut nearby, disk) = nearby(8);
        let mut card = Kept::new(8);
        card.works = false;
        frame(&mut nearby, &mut card);
        disk.read();
        let notes = frame(&mut nearby, &mut card).1;
        let why = "Direct3D failed at Close".to_owned();
        assert_eq!(notes, [Note::StepsAside(why)]);
        assert_eq!(card.calls, 1);
        assert!(nearby.is_empty());
    }

    #[test]
    fn without_a_thread_to_read_the_ground_is_left_to_the_game() {
        let (mut nearby, disk) = nearby(8);
        drop(disk);
        let mut card = Kept::new(8);
        let notes = frame(&mut nearby, &mut card).1;
        assert_eq!(
            notes,
            [Note::StepsAside(
                "the thread that reads the ground is gone".to_owned()
            )]
        );
        assert!(nearby.stands_aside());
    }

    #[test]
    fn stepping_aside_is_told_once_with_its_reason() {
        let (mut nearby, _disk) = nearby(8);
        nearby.step_aside("no memory".to_owned());
        let none = None::<&mut Kept>;
        assert_eq!(
            nearby.end_frame(Instant::now(), none),
            [Note::StepsAside("no memory".to_owned())]
        );
        assert_eq!(nearby.end_frame(Instant::now(), None::<&mut Kept>), []);
    }

    #[test]
    fn what_comes_after_the_card_is_gone_is_left_and_all_is_read_again() {
        let (mut nearby, disk) = nearby(4);
        let mut card = Kept::new(8);
        frame(&mut nearby, &mut card);
        let first = disk.read();
        nearby.forget();
        assert!(nearby.is_empty());
        // the places are free once the reading for them is over
        assert_eq!(nearby.end_frame(Instant::now(), None::<&mut Kept>), []);
        assert_eq!(card.blocks, []);
        frame(&mut nearby, &mut card);
        let second = disk.read();
        assert_eq!(first, second);
        frame(&mut nearby, &mut card);
        assert!(frame(&mut nearby, &mut card).0);
        assert_eq!(card.blocks.len(), 4);
    }

    #[test]
    fn a_new_texture_pool_brings_the_ground_in_again() {
        let (mut nearby, disk) = nearby(8);
        let mut card = Kept::new(8);
        // the pool of the startup, with no ground there yet
        assert!(!nearby.pool_made(1));
        frame(&mut nearby, &mut card);
        let first = disk.read();
        frame(&mut nearby, &mut card);
        assert!(!nearby.pool_made(1));
        assert!(frame(&mut nearby, &mut card).0);

        assert!(nearby.pool_made(2));
        // not there from the first question on, or a hole is drawn
        assert_eq!(frame(&mut nearby, &mut card), (false, vec![]));
        assert_eq!(disk.read(), first);
        frame(&mut nearby, &mut card);
        assert!(!nearby.pool_made(2));
        assert!(frame(&mut nearby, &mut card).0);
        assert_eq!(card.blocks.len(), 8);
    }

    #[test]
    fn a_new_texture_pool_while_blocks_are_read_has_them_read_again() {
        let (mut nearby, disk) = nearby(8);
        let mut card = Kept::new(8);
        frame(&mut nearby, &mut card);
        let first = disk.read();
        assert!(nearby.pool_made(1));
        frame(&mut nearby, &mut card);
        assert_eq!(card.blocks, []);
        let blocks = |wanted: &[Wanted]| -> Vec<Block> {
            wanted.iter().map(|wanted| wanted.block).collect()
        };
        assert_eq!(blocks(&disk.read()), blocks(&first));
        frame(&mut nearby, &mut card);
        assert!(frame(&mut nearby, &mut card).0);
    }

    #[test]
    fn the_ground_comes_back_where_the_card_went_with_every_place_waited_for() {
        let (mut nearby, disk) = nearby(4);
        let mut card = Kept::new(8);
        frame(&mut nearby, &mut card);
        disk.read();
        nearby.forget();
        let mut there = false;
        for _ in 0..4 {
            there = nearby.ask(&HEIGHTS, tile(), 2);
            // a new card is only made once there is something for it
            let card = (!nearby.is_empty()).then_some(&mut card);
            nearby.end_frame(Instant::now(), card);
            disk.read();
        }
        assert!(there);
    }

    #[test]
    fn too_much_ground_is_told_once_where_it_stays_so() {
        let (mut nearby, disk) = nearby(4);
        let mut card = Kept::new(8);
        let mut told = Vec::new();
        for number in 0..200 {
            nearby.ask(&HEIGHTS, Tile::new(1, 8, 8).unwrap(), 2);
            let notes = frame(&mut nearby, &mut card).1;
            disk.read();
            if notes.contains(&Note::Crowded) {
                told.push(number);
            }
        }
        assert_eq!(told, [CROWDED - 1]);
    }

    #[test]
    fn a_short_crowd_is_not_worth_a_line() {
        let (mut nearby, disk) = nearby(4);
        let mut card = Kept::new(8);
        // the ground at the car has its places first
        frame(&mut nearby, &mut card);
        disk.read();
        for _ in 0..5 {
            for _ in 1..CROWDED {
                nearby.ask(&HEIGHTS, Tile::new(1, 8, 8).unwrap(), 2);
                assert!(!frame(&mut nearby, &mut card).1.contains(&Note::Crowded));
                disk.read();
            }
            // and then only as much as there is room for
            assert!(!frame(&mut nearby, &mut card).1.contains(&Note::Crowded));
        }
    }

    #[test]
    fn the_summary_counts_what_landed() {
        let (mut nearby, disk) = nearby(8);
        assert_eq!(
            nearby.summary(),
            "no ground came in by block, which only free roam has"
        );
        let mut card = Kept::new(3);
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        nearby.ask(&HEIGHTS, tile(), 2);
        nearby.end_frame(start, Some(&mut card));
        disk.read();
        for ms in [20, 45, 60] {
            nearby.end_frame(after(ms), Some(&mut card));
        }
        assert_eq!(
            nearby.summary(),
            "brought in 4 blocks of the ground near the car, 4 at once at the most, the slowest in 45 ms"
        );
        nearby.step_aside(String::new());
        assert_eq!(
            nearby.summary(),
            "brought in 4 blocks of the ground near the car, 4 at once at the most, the slowest in 45 ms, then left the ground to the game"
        );
    }
}
