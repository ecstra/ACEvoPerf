//! What the exception handler keeps of each exception, and the fixed ring it
//! writes them into without allocating or locking, which one reader drains,
//! oldest first.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering, fence};

/// How many records the ring holds between two drains.
pub const SLOTS: usize = 256;

/// How many return addresses a record keeps.
pub const MAX_FRAMES: usize = 24;

/// What a slot's sequence reads while a writer fills it.
const WRITING: u64 = u64::MAX;

/// The codes Windows raises as notices for debuggers, thread names and
/// debug output, which are no failure of the game's.
const SKIPPED: [u32; 3] = [0x406D_1388, 0x4001_0006, 0x4001_000A];

/// Whether an exception code is a notice the log leaves out.
pub fn is_skipped(code: u32) -> bool {
    SKIPPED.contains(&code)
}

/// Copies the return addresses from the one the exception was raised at
/// into `frames`, which drops the handler's and Windows' dispatcher frames
/// above it, and answers how many it copied. Where the raise is not among
/// them, every frame is kept.
pub fn frames_from_raise(
    captured: &[usize],
    raised_at: usize,
    frames: &mut [usize; MAX_FRAMES],
) -> usize {
    let start = captured
        .iter()
        .position(|&frame| frame == raised_at)
        .unwrap_or(0);
    let kept = captured.get(start..).unwrap_or_default();
    let mut count = 0;
    for (slot, &frame) in frames.iter_mut().zip(kept) {
        *slot = frame;
        count += 1;
    }
    count
}

/// One exception as the handler saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub code: u32,
    pub thread_id: u32,
    /// Where the exception was raised.
    pub address: usize,
    /// The first four of the exception's parameters, which for a C++
    /// exception are the magic number, the object, the throw information
    /// and the base of the module that threw.
    pub params: [usize; 4],
    pub frames: [usize; MAX_FRAMES],
    pub frame_count: usize,
}

struct Slot {
    sequence: AtomicU64,
    code: AtomicU32,
    thread_id: AtomicU32,
    address: AtomicUsize,
    params: [AtomicUsize; 4],
    frames: [AtomicUsize; MAX_FRAMES],
    frame_count: AtomicUsize,
}

impl Slot {
    const fn new() -> Self {
        Slot {
            sequence: AtomicU64::new(WRITING),
            code: AtomicU32::new(0),
            thread_id: AtomicU32::new(0),
            address: AtomicUsize::new(0),
            params: [const { AtomicUsize::new(0) }; 4],
            frames: [const { AtomicUsize::new(0) }; MAX_FRAMES],
            frame_count: AtomicUsize::new(0),
        }
    }

    fn write(&self, record: &Record) {
        self.code.store(record.code, Ordering::Relaxed);
        self.thread_id.store(record.thread_id, Ordering::Relaxed);
        self.address.store(record.address, Ordering::Relaxed);
        for (slot, value) in self.params.iter().zip(record.params) {
            slot.store(value, Ordering::Relaxed);
        }
        for (slot, value) in self.frames.iter().zip(record.frames) {
            slot.store(value, Ordering::Relaxed);
        }
        self.frame_count
            .store(record.frame_count, Ordering::Relaxed);
    }

    fn read(&self) -> Record {
        let mut record = Record {
            code: self.code.load(Ordering::Relaxed),
            thread_id: self.thread_id.load(Ordering::Relaxed),
            address: self.address.load(Ordering::Relaxed),
            params: [0; 4],
            frames: [0; MAX_FRAMES],
            frame_count: self.frame_count.load(Ordering::Relaxed),
        };
        for (value, slot) in record.params.iter_mut().zip(&self.params) {
            *value = slot.load(Ordering::Relaxed);
        }
        for (value, slot) in record.frames.iter_mut().zip(&self.frames) {
            *value = slot.load(Ordering::Relaxed);
        }
        record
    }
}

/// The ring itself. Any thread may push, and one thread drains.
pub(crate) struct Ring {
    next: AtomicU64,
    read: AtomicU64,
    slots: [Slot; SLOTS],
}

impl Ring {
    #[expect(
        clippy::large_stack_arrays,
        reason = "the process's ring is a static built at compile time, and only tests build one at run time"
    )]
    pub(crate) const fn new() -> Self {
        Ring {
            next: AtomicU64::new(0),
            read: AtomicU64::new(0),
            slots: [const { Slot::new() }; SLOTS],
        }
    }

    /// Writes one record over the oldest slot.
    pub(crate) fn push(&self, record: &Record) {
        let index = self.next.fetch_add(1, Ordering::AcqRel);
        let Some(slot) = self.slot(index) else {
            return;
        };
        slot.sequence.store(WRITING, Ordering::Relaxed);
        fence(Ordering::Release);
        slot.write(record);
        slot.sequence.store(index, Ordering::Release);
    }

    /// Moves every record written since the last drain into `out`, oldest
    /// first, and answers how many were overwritten before they could be
    /// read. A record still being written waits for the next drain.
    pub(crate) fn drain(&self, out: &mut Vec<Record>) -> u64 {
        let end = self.next.load(Ordering::Acquire);
        let start = self.read.load(Ordering::Relaxed);
        let mut lost = 0;
        let mut read_to = start;
        for index in start..end {
            let Some(slot) = self.slot(index) else {
                break;
            };
            let sequence = slot.sequence.load(Ordering::Acquire);
            // A push that took the slot has not finished writing it.
            if sequence == WRITING || sequence < index {
                break;
            }
            let record = slot.read();
            fence(Ordering::Acquire);
            // A sequence only grows, so one that still reads `index` was not
            // overwritten by a newer push, before the read or during it.
            if slot.sequence.load(Ordering::Relaxed) == index {
                out.push(record);
            } else {
                lost += 1;
            }
            read_to = index + 1;
        }
        self.read.store(read_to, Ordering::Relaxed);
        lost
    }

    fn slot(&self, index: u64) -> Option<&Slot> {
        let position = usize::try_from(index % SLOTS as u64).ok()?;
        self.slots.get(position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(code: u32) -> Record {
        let mut frames = [0; MAX_FRAMES];
        frames[0] = 0x7FF7_E01F_6F7A;
        frames[1] = 0x7FF7_E01F_683D;
        Record {
            code,
            thread_id: 0x1F1DC,
            address: 0x7FFC_C0BD_56CA,
            params: [
                0x1993_0520,
                0x4C_F634_A000,
                0x7FF7_E3E8_8650,
                0x7FF7_DD78_0000,
            ],
            frames,
            frame_count: 2,
        }
    }

    #[test]
    fn a_record_comes_back_as_it_went_in() {
        let ring = Box::new(Ring::new());
        ring.push(&record(0xE06D_7363));
        let mut out = Vec::new();
        assert_eq!(ring.drain(&mut out), 0);
        assert_eq!(out, [record(0xE06D_7363)]);
    }

    #[test]
    fn records_drain_oldest_first_and_only_once() {
        let ring = Box::new(Ring::new());
        for code in 1..=3 {
            ring.push(&record(code));
        }
        let mut out = Vec::new();
        assert_eq!(ring.drain(&mut out), 0);
        assert_eq!(out.iter().map(|r| r.code).collect::<Vec<_>>(), [1, 2, 3]);
        out.clear();
        assert_eq!(ring.drain(&mut out), 0);
        assert_eq!(out, Vec::new());
    }

    #[test]
    fn an_overfull_ring_keeps_the_newest_and_counts_the_lost() {
        let ring = Box::new(Ring::new());
        let pushed = u32::try_from(SLOTS).unwrap() + 44;
        for code in 0..pushed {
            ring.push(&record(code));
        }
        let mut out = Vec::new();
        assert_eq!(ring.drain(&mut out), 44);
        assert_eq!(out.len(), SLOTS);
        assert_eq!(out.first().map(|r| r.code), Some(44));
        assert_eq!(out.last().map(|r| r.code), Some(pushed - 1));
    }

    #[test]
    fn a_second_overflow_counts_only_its_own_lost() {
        let ring = Box::new(Ring::new());
        for code in 0..10 {
            ring.push(&record(code));
        }
        let mut out = Vec::new();
        assert_eq!(ring.drain(&mut out), 0);
        out.clear();
        let pushed = u32::try_from(SLOTS).unwrap() + 5;
        for code in 0..pushed {
            ring.push(&record(1000 + code));
        }
        assert_eq!(ring.drain(&mut out), 5);
        assert_eq!(out.len(), SLOTS);
        assert_eq!(out.first().map(|r| r.code), Some(1005));
    }

    /// Takes the next index as a push does, without writing its slot yet.
    fn start_a_push(ring: &Ring) -> u64 {
        let index = ring.next.fetch_add(1, Ordering::AcqRel);
        ring.slot(index)
            .unwrap()
            .sequence
            .store(WRITING, Ordering::Release);
        index
    }

    fn finish_a_push(ring: &Ring, index: u64, record: &Record) {
        let slot = ring.slot(index).unwrap();
        slot.write(record);
        slot.sequence.store(index, Ordering::Release);
    }

    #[test]
    fn a_record_still_being_written_waits_for_the_next_drain() {
        let ring = Box::new(Ring::new());
        ring.push(&record(1));
        let writing = start_a_push(&ring);
        ring.push(&record(3));
        let mut out = Vec::new();
        assert_eq!(ring.drain(&mut out), 0);
        assert_eq!(out.iter().map(|r| r.code).collect::<Vec<_>>(), [1]);
        out.clear();
        finish_a_push(&ring, writing, &record(2));
        assert_eq!(ring.drain(&mut out), 0);
        assert_eq!(out.iter().map(|r| r.code).collect::<Vec<_>>(), [2, 3]);
    }

    #[test]
    fn a_slot_still_holding_the_last_lap_waits_for_the_next_drain() {
        let ring = Box::new(Ring::new());
        for code in 0..u32::try_from(SLOTS).unwrap() {
            ring.push(&record(code));
        }
        let mut out = Vec::new();
        assert_eq!(ring.drain(&mut out), 0);
        out.clear();
        let taken = ring.next.fetch_add(1, Ordering::AcqRel);
        ring.push(&record(2));
        assert_eq!(ring.drain(&mut out), 0);
        assert_eq!(out, Vec::new());
        finish_a_push(&ring, taken, &record(1));
        assert_eq!(ring.drain(&mut out), 0);
        assert_eq!(out.iter().map(|r| r.code).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn a_slot_a_newer_push_took_over_is_counted_lost() {
        let ring = Box::new(Ring::new());
        ring.push(&record(1));
        ring.push(&record(2));
        let lapped = u64::try_from(SLOTS).unwrap();
        ring.slot(0)
            .unwrap()
            .sequence
            .store(lapped, Ordering::Release);
        let mut out = Vec::new();
        assert_eq!(ring.drain(&mut out), 1);
        assert_eq!(out.iter().map(|r| r.code).collect::<Vec<_>>(), [2]);
    }

    #[test]
    fn windows_notices_are_skipped() {
        assert!(is_skipped(0x406D_1388));
        assert!(is_skipped(0x4001_0006));
        assert!(is_skipped(0x4001_000A));
    }

    #[test]
    fn real_exceptions_are_kept() {
        assert!(!is_skipped(0xE06D_7363));
        assert!(!is_skipped(0xC000_0005));
        assert!(!is_skipped(0x8000_0003));
    }

    #[test]
    fn frames_start_at_the_raise() {
        let captured = [0x10, 0x20, 0x30, 0x40, 0x50];
        let mut frames = [0; MAX_FRAMES];
        assert_eq!(frames_from_raise(&captured, 0x30, &mut frames), 3);
        assert_eq!(frames[..3], [0x30, 0x40, 0x50]);
    }

    #[test]
    fn every_frame_is_kept_when_the_raise_is_not_among_them() {
        let captured = [0x10, 0x20, 0x30];
        let mut frames = [0; MAX_FRAMES];
        assert_eq!(frames_from_raise(&captured, 0x99, &mut frames), 3);
        assert_eq!(frames[..3], [0x10, 0x20, 0x30]);
    }

    #[test]
    fn frames_past_the_record_s_room_are_dropped() {
        let captured: Vec<usize> = (1..=MAX_FRAMES + 8).collect();
        let mut frames = [0; MAX_FRAMES];
        assert_eq!(frames_from_raise(&captured, 1, &mut frames), MAX_FRAMES);
        assert_eq!(frames.last(), Some(&MAX_FRAMES));
    }
}
