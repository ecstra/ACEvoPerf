//! What one of the game's threads is in the middle of, and the calls that
//! led there. A development build looks now and then to name what a long
//! frame is spent on (BUG-028), and which thread holds a lock that another
//! one waits for (BUG-034).
//!
//! The thread stands still only while its registers and its stack are
//! copied. It may hold any lock then, so nothing else is called meanwhile
//! but the reading of its block, which goes straight to Windows' kernel.
//! The calls are worked out from the copy once it runs again.

use std::fmt;
use std::ptr;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use acevo_sys::ntdll::{
    BLOCK_STACK_HIGH, BLOCK_STACK_LOW, NtQueryInformationThread, ThreadBasicInformation,
    ThreadBasics,
};
use acevo_sys::win32::{
    CONTEXT, CONTEXT_FULL_AMD64, CloseHandle, GetCurrentProcessId, GetCurrentThreadId,
    GetModuleHandleW, GetProcAddress, GetProcessIdOfThread, GetThreadContext, HANDLE, OpenThread,
    ResumeThread, RtlLookupFunctionEntry, RtlVirtualUnwind, SuspendThread, THREAD_GET_CONTEXT,
    THREAD_QUERY_INFORMATION, THREAD_SUSPEND_RESUME,
};

use crate::process::{read_pointer, read_words};

/// The most of a stack that is copied, in bytes. What lies deeper is left
/// out, and the calls end there.
const MOST: usize = 256 * 1_024;

/// The most calls that are followed.
const DEEPEST: usize = 64;

/// The words of a stack, which Windows wants at every sixteenth byte.
const WORD: usize = size_of::<u128>();

/// The registers a function gives back as it found them, in which one keeps
/// what it goes on needing over a call.
const KEPT: usize = 8;

/// One thread of the game.
pub struct Watched {
    handle: HANDLE,
    id: u32,
    /// Where Windows keeps its block, which names the stack it runs on.
    block: usize,
}

/// The largest stack that is looked at, in bytes. The game's are 1 MB. A
/// thread that changes from one fiber to another has the one's lowest address
/// beside the other's highest for a moment, which can lie gigabytes apart.
const LARGEST: usize = 64 * 1_024 * 1_024;

/// The lowest and the highest address of a stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bounds {
    low: usize,
    high: usize,
}

impl Bounds {
    /// The two, where they can be those of one stack.
    fn new(low: usize, high: usize) -> Option<Bounds> {
        let size = high.checked_sub(low)?;
        (size > 0 && size <= LARGEST).then_some(Bounds { low, high })
    }
}

// SAFETY: a handle is a number that any thread may use, and the block's address is only handed to Windows to read.
unsafe impl Send for Watched {}

// SAFETY: as above, and Windows takes calls on one handle from any thread.
unsafe impl Sync for Watched {}

impl fmt::Debug for Watched {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Watched")
            .field("block", &self.block)
            .finish_non_exhaustive()
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        // SAFETY: the handle was opened for this value and is closed once, here.
        unsafe { CloseHandle(self.handle) };
    }
}

/// Windows wants a thread's registers at every sixteenth byte.
#[repr(C, align(16))]
struct Registers(CONTEXT);

/// Where a thread's registers and stack are copied to, made beforehand.
pub struct Room {
    registers: Box<Registers>,
    /// As large as the whole stack, so that nothing read from it by a
    /// frame's size lies outside.
    stack: Vec<u128>,
    /// What the last thread looked at kept in its registers as it asked for
    /// a lock and did not get it.
    asked: Option<[u64; KEPT]>,
}

impl Room {
    /// Room for a stack of so many bytes.
    fn new(bytes: usize) -> Room {
        Room {
            // SAFETY: a context is numbers alone, for which zeros are values.
            registers: Box::new(Registers(unsafe { std::mem::zeroed() })),
            stack: vec![0; bytes.div_ceil(WORD)],
            asked: None,
        }
    }

    /// The thread that holds the lock which the last thread looked at was
    /// waiting for, where it was waiting for one of Windows' critical
    /// sections and somebody still holds it.
    pub fn holder(&self) -> Option<u32> {
        self.asked?.into_iter().find_map(holder)
    }
}

/// The thread that holds the critical section at `section`, where one lies
/// there and is held.
fn holder(section: u64) -> Option<u32> {
    let section = usize::try_from(section).ok().filter(|own| *own != 0)?;
    // what it is watched by, two counts, its owner, what it waits on and how long it spins
    let [_, counts, owner, _, _] = read_words(section)?;
    // the second count is how often its owner took it
    let taken = i32::try_from(counts >> 32).ok()?;
    let owner = u32::try_from(owner).ok()?;
    (taken > 0 && owner != 0 && owner.is_multiple_of(4)).then_some(owner)
}

impl fmt::Debug for Room {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Room")
            .field("bytes", &self.stack.len().saturating_mul(WORD))
            .finish_non_exhaustive()
    }
}

/// The copied part of a stack, by the addresses it had.
#[derive(Clone, Copy)]
struct Copied {
    from: usize,
    to: usize,
    /// Where `from` lies in the copy.
    at: usize,
}

impl Copied {
    /// The same place in the copy, for an address in the part of the stack
    /// that was copied, and any other number as it is.
    fn moved(self, value: u64) -> u64 {
        let place = usize::try_from(value)
            .ok()
            .filter(|own| (self.from..self.to).contains(own));
        place
            .and_then(|own| self.at.checked_add(own.checked_sub(self.from)?))
            .and_then(|own| u64::try_from(own).ok())
            .unwrap_or(value)
    }

    /// Whether a whole address can be read at `at` in the copy.
    fn holds(self, at: usize) -> bool {
        let end = self.at.saturating_add(self.to.saturating_sub(self.from));
        at >= self.at && at.saturating_add(8) <= end && at.is_multiple_of(8)
    }
}

/// The thread that asks, for another one to look at.
pub fn this_thread() -> Option<Watched> {
    // SAFETY: the call takes nothing and answers a number.
    thread(unsafe { GetCurrentThreadId() })
}

/// The thread of this process with the number `id`, where it still runs.
pub fn thread(id: u32) -> Option<Watched> {
    let access = THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION;
    // SAFETY: OpenThread takes plain values and answers a handle or null.
    let handle = unsafe { OpenThread(access, 0, id) };
    if handle.is_null() {
        return None;
    }
    let mut watched = Watched {
        handle,
        id,
        block: 0,
    };
    // SAFETY: the handle was opened above with the right to ask this.
    let process = unsafe { GetProcessIdOfThread(handle) };
    // SAFETY: the call takes nothing and answers a number.
    if process != unsafe { GetCurrentProcessId() } {
        return None;
    }
    let mut basics = ThreadBasics::default();
    let size = u32::try_from(size_of::<ThreadBasics>()).ok()?;
    // SAFETY: the handle was opened above with the right to ask this, and Windows writes no more than the size into a struct of that size on this stack.
    let status = unsafe {
        NtQueryInformationThread(
            handle,
            ThreadBasicInformation,
            (&raw mut basics).cast(),
            size,
            ptr::null_mut(),
        )
    };
    watched.block = basics.block;
    // its stack is read at each look, since it may be changing it right now
    (status >= 0 && watched.block != 0).then_some(watched)
}

impl Watched {
    /// Room for this thread.
    pub fn room(&self) -> Room {
        let bytes = self
            .stack()
            .map_or(0, |stack| stack.high.saturating_sub(stack.low));
        Room::new(bytes)
    }

    /// The stack it runs on right now, which for one that runs fibers is the
    /// fiber's.
    fn stack(&self) -> Option<Bounds> {
        let at = |place| self.block.checked_add(place).and_then(read_pointer);
        Bounds::new(at(BLOCK_STACK_LOW)?, at(BLOCK_STACK_HIGH)?)
    }

    /// Puts the address the thread is at into `calls`, and behind it those
    /// that each call goes back to, the innermost first. Gives how long the
    /// thread stood still for it, or none where it could not be looked at,
    /// as by itself.
    pub fn calls(&self, room: &mut Room, calls: &mut Vec<usize>) -> Option<Duration> {
        calls.clear();
        room.asked = None;
        // SAFETY: the call takes nothing and answers a number.
        if self.id == unsafe { GetCurrentThreadId() } {
            return None;
        }
        // its stack may be another one than last time, and room is made before it stands still
        let words = self.room_for()?.div_ceil(WORD);
        if room.stack.len() < words {
            room.stack.resize(words, 0);
        }
        room.registers.0.ContextFlags = CONTEXT_FULL_AMD64;
        let since = Instant::now();
        // SAFETY: the handle was opened with the right to do this and is open as long as this value.
        if unsafe { SuspendThread(self.handle) } == u32::MAX {
            return None;
        }
        // from here to the thread's going on nothing may be called that could want a lock of its
        // SAFETY: the registers lie at every sixteenth byte, are as large as asked for and outlive the call.
        let known = unsafe { GetThreadContext(self.handle, &raw mut room.registers.0) } != 0;
        let copied = if known { self.copy(room) } else { None };
        // SAFETY: as for the first call, and it undoes that one.
        unsafe { ResumeThread(self.handle) };
        let held = since.elapsed();
        room.asked = walk(&mut room.registers.0, copied?, calls);
        Some(held)
    }

    /// How many bytes its stack may take.
    fn room_for(&self) -> Option<usize> {
        let stack = self.stack()?;
        stack.high.checked_sub(stack.low)
    }

    /// Copies the stack from where the thread is, each byte to the place it
    /// has in the stack.
    fn copy(&self, room: &mut Room) -> Option<Copied> {
        let stack = self.stack()?;
        let from = usize::try_from(room.registers.0.Rsp).ok()?;
        // a thread that runs on a stack of another kind is left alone
        if from < stack.low || from >= stack.high {
            return None;
        }
        let to = stack.high.min(from.checked_add(MOST)?);
        let into = from.checked_sub(stack.low)?;
        let bytes = to.checked_sub(from)?;
        if into.checked_add(bytes)? > room.stack.len().checked_mul(WORD)? {
            return None;
        }
        // SAFETY: `into` lies inside the room, as checked above.
        let at = unsafe { room.stack.as_mut_ptr().cast::<u8>().add(into) };
        // SAFETY: a stack is there from where its thread is up to its highest address, the thread stands still, and the room holds as many bytes, as checked above.
        unsafe { ptr::copy_nonoverlapping(ptr::with_exposed_provenance::<u8>(from), at, bytes) };
        Some(Copied {
            from,
            to,
            at: at.addr(),
        })
    }
}

/// Where Windows' own taking of a critical section starts.
fn taking_a_lock() -> Option<usize> {
    static START: OnceLock<Option<usize>> = OnceLock::new();
    *START.get_or_init(|| {
        let name: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
        // SAFETY: the name ends in a NUL and outlives the call, which keeps no pointer to it.
        let ntdll = unsafe { GetModuleHandleW(name.as_ptr()) };
        if ntdll.is_null() {
            return None;
        }
        // SAFETY: ntdll stays loaded as long as the process, and the name ends in a NUL.
        let start = unsafe { GetProcAddress(ntdll, c"RtlEnterCriticalSection".as_ptr().cast()) }?;
        Some(start as usize)
    })
}

/// Follows the calls in the copy, frame by frame, as Windows itself does it
/// for an exception. Gives what the thread kept in its registers as it asked
/// for a lock, where it is in the middle of that.
fn walk(registers: &mut CONTEXT, stack: Copied, calls: &mut Vec<usize>) -> Option<[u64; KEPT]> {
    let mut asked = None;
    registers.Rsp = stack.moved(registers.Rsp);
    while calls.len() < DEEPEST {
        // each frame gives back what it kept of these, addresses in the stack among them
        for own in [
            &mut registers.Rbx,
            &mut registers.Rbp,
            &mut registers.Rsi,
            &mut registers.Rdi,
            &mut registers.R12,
            &mut registers.R13,
            &mut registers.R14,
            &mut registers.R15,
        ] {
            *own = stack.moved(*own);
        }
        let Ok(at) = usize::try_from(registers.Rip) else {
            break;
        };
        let known = usize::try_from(registers.Rsp).is_ok_and(|top| stack.holds(top));
        if at == 0 || !known {
            break;
        }
        calls.push(at);
        let kept = [
            registers.Rdi,
            registers.Rbx,
            registers.Rsi,
            registers.Rbp,
            registers.R12,
            registers.R13,
            registers.R14,
            registers.R15,
        ];
        let Some(function) = step_out(registers) else {
            break;
        };
        if asked.is_none() && function != 0 && taking_a_lock() == Some(function) {
            asked = Some(kept);
        }
    }
    asked
}

/// Takes the registers back to what they are after the frame's return. Gives
/// where the frame's function starts, or 0 where Windows does not know it.
fn step_out(registers: &mut CONTEXT) -> Option<usize> {
    let mut base = 0;
    // SAFETY: the call takes any address, writes the base it finds and takes no table of past answers.
    let entry = unsafe { RtlLookupFunctionEntry(registers.Rip, &raw mut base, ptr::null_mut()) };
    if entry.is_null() {
        // a function that keeps nothing on the stack has its way back on top
        let top = usize::try_from(registers.Rsp).ok()?;
        // SAFETY: the caller checked that a whole address can be read there, in the copy.
        registers.Rip = unsafe { ptr::with_exposed_provenance::<u64>(top).read() };
        registers.Rsp = registers.Rsp.saturating_add(8);
        return Some(0);
    }
    // SAFETY: Windows gave the entry just now, and it stays as long as its module.
    let start = unsafe { entry.read() }.BeginAddress;
    let start = usize::try_from(base.saturating_add(u64::from(start))).ok()?;
    let (mut data, mut frame) = (ptr::null_mut(), 0);
    // SAFETY: the entry and its base are the ones Windows just gave for this address, the registers name a copy as large as the whole stack, and no handler is asked for.
    unsafe {
        RtlVirtualUnwind(
            0,
            base,
            registers.Rip,
            entry,
            registers,
            &raw mut data,
            &raw mut frame,
            ptr::null_mut(),
        )
    };
    Some(start)
}

#[cfg(test)]
mod tests {
    use std::cell::UnsafeCell;
    use std::hint::black_box;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc;
    use std::thread;

    use acevo_sys::win32::{
        CRITICAL_SECTION, EnterCriticalSection, InitializeCriticalSection, LeaveCriticalSection,
    };

    use super::*;

    /// One of Windows' own locks.
    struct Lock(UnsafeCell<CRITICAL_SECTION>);

    // SAFETY: a critical section is made to be used from any thread, and only Windows' own calls touch it.
    unsafe impl Sync for Lock {}

    #[test]
    fn the_thread_that_holds_the_lock_another_waits_for_is_named() {
        // SAFETY: a critical section is numbers alone, which the call below sets.
        let lock = Lock(UnsafeCell::new(unsafe { std::mem::zeroed() }));
        // SAFETY: the lock stays where it is until both threads are done with it.
        unsafe { InitializeCriticalSection(lock.0.get()) };
        let (say, heard) = mpsc::channel();
        // SAFETY: the call takes nothing and answers a number.
        let own = unsafe { GetCurrentThreadId() };
        // SAFETY: the lock was made above.
        unsafe { EnterCriticalSection(lock.0.get()) };
        thread::scope(|scope| {
            let lock = &lock;
            scope.spawn(move || {
                say.send(this_thread().unwrap()).unwrap();
                // SAFETY: as above, and it is given back right after.
                unsafe { EnterCriticalSection(lock.0.get()) };
                // SAFETY: this thread took it one line before.
                unsafe { LeaveCriticalSection(lock.0.get()) };
            });
            let waiting = heard.recv().unwrap();
            let (mut room, mut calls) = (waiting.room(), Vec::new());
            let since = Instant::now();
            let mut found = None;
            while found.is_none() && since.elapsed() < Duration::from_secs(5) {
                waiting.calls(&mut room, &mut calls);
                found = room.holder();
            }
            // SAFETY: this thread took it above.
            unsafe { LeaveCriticalSection(lock.0.get()) };
            assert_eq!(found, Some(own));
        });
        // nobody holds it any more
        assert_eq!(holder(u64::try_from(lock.0.get().addr()).unwrap()), None);
        assert_eq!(holder(0), None);
    }

    #[test]
    fn two_addresses_of_different_stacks_are_not_taken_for_one() {
        let low = 0x1D0_0000_0000;
        let mb = 1_024 * 1_024;
        for (high, one) in [
            (low + mb, true),
            (low + 64 * mb, true),
            // what the drive of 2026-12-25 had, for which 11 GB were taken
            (low + 64 * mb + 1, false),
            (low + 5_694 * mb, false),
            (low, false),
            (low - mb, false),
        ] {
            let bounds = one.then_some(Bounds { low, high });
            assert_eq!(Bounds::new(low, high), bounds, "{high:#X}");
        }
    }

    #[test]
    fn only_a_running_thread_of_this_process_is_looked_at() {
        let ended = thread::spawn(|| {
            // SAFETY: the call takes nothing and answers a number.
            unsafe { GetCurrentThreadId() }
        });
        let ended = ended.join().unwrap();
        // its number may serve another one of this process by now, which then runs
        if let Some(watched) = super::thread(ended) {
            assert!(watched.stack().is_some());
        }
        // one that looked at itself would stand still for good
        let own = this_thread().unwrap();
        assert_eq!(own.calls(&mut own.room(), &mut Vec::new()), None);
        assert!(super::thread(0).is_none());
        // the kernel's own process has threads that nobody may open
        assert!(super::thread(4).is_none());
    }

    static STOP: AtomicBool = AtomicBool::new(false);
    static ROUNDS: AtomicU64 = AtomicU64::new(0);

    #[inline(never)]
    fn innermost(room: &mut [u64; 64]) -> u64 {
        while !STOP.load(Ordering::Relaxed) {
            ROUNDS.fetch_add(1, Ordering::Relaxed);
            room[7] = room[7].wrapping_add(black_box(1));
        }
        room[7]
    }

    #[inline(never)]
    fn middle(depth: u32) -> u64 {
        // a frame of its own size, so the way back is not on top
        let mut room = [black_box(u64::from(depth)); 64];
        let more = if depth == 0 {
            innermost(&mut room)
        } else {
            middle(depth - 1)
        };
        black_box(room[3]).wrapping_add(more)
    }

    #[inline(never)]
    fn outermost() -> u64 {
        black_box(middle(black_box(3))).wrapping_add(1)
    }

    /// Where the function that holds an address starts.
    fn start_of(address: usize) -> usize {
        let mut base = 0;
        // SAFETY: as in `step_out`.
        let entry = unsafe {
            RtlLookupFunctionEntry(
                u64::try_from(address).unwrap(),
                &raw mut base,
                ptr::null_mut(),
            )
        };
        assert!(!entry.is_null());
        // SAFETY: Windows gave the entry, which stays as long as its module.
        let entry = unsafe { entry.read() };
        usize::try_from(base).unwrap() + usize::try_from(entry.BeginAddress).unwrap()
    }

    #[test]
    fn the_calls_of_a_running_thread_are_followed_to_its_start() {
        let (say, heard) = mpsc::channel();
        let running = thread::spawn(move || {
            say.send(this_thread().unwrap()).unwrap();
            outermost()
        });
        let watched = heard.recv().unwrap();
        while ROUNDS.load(Ordering::Relaxed) < 1_000 {
            thread::yield_now();
        }
        let (mut room, mut calls) = (watched.room(), Vec::new());
        for _ in 0..50 {
            let held = watched.calls(&mut room, &mut calls).unwrap();
            assert!(held < Duration::from_secs(1));
            // without optimisation the innermost calls small ones of the standard library
            let spins = start_of(innermost as fn(&mut [u64; 64]) -> u64 as usize);
            let starts = calls.iter().copied().map(start_of);
            let starts: Vec<_> = starts.skip_while(|start| *start != spins).collect();
            let [own, a, b, c, d, out, ..] = starts[..] else {
                panic!("{starts:?}");
            };
            assert_eq!(
                own,
                start_of(innermost as fn(&mut [u64; 64]) -> u64 as usize)
            );
            let middle = start_of(middle as fn(u32) -> u64 as usize);
            assert_eq!([a, b, c, d], [middle; 4]);
            assert_eq!(out, start_of(outermost as fn() -> u64 as usize));
            // and on through the thread's own start
            assert!(starts.len() > 7, "{starts:?}");
        }
        // the thread went on after each look
        let rounds = ROUNDS.load(Ordering::Relaxed);
        while ROUNDS.load(Ordering::Relaxed) == rounds {
            thread::yield_now();
        }
        STOP.store(true, Ordering::Relaxed);
        running.join().unwrap();
        // one that is over cannot be looked at, and does not hang the one that looks
        watched.calls(&mut room, &mut calls);
        assert!(calls.len() <= DEEPEST);
    }

    #[test]
    fn an_address_in_the_stack_moves_with_the_copy_and_no_other_does() {
        let copied = Copied {
            from: 0x1000,
            to: 0x1100,
            at: 0x9000,
        };
        for (own, moved) in [
            (0x1000, 0x9000),
            (0x1048, 0x9048),
            (0x10FF, 0x90FF),
            (0x0FFF, 0x0FFF),
            (0x1100, 0x1100),
            (0, 0),
            (u64::MAX, u64::MAX),
        ] {
            assert_eq!(copied.moved(own), moved, "{own:#X}");
        }
        for (at, holds) in [
            (0x9000, true),
            (0x90F8, true),
            (0x90FC, false),
            (0x9100, false),
            (0x8FF8, false),
            (0x9004, false),
        ] {
            assert_eq!(copied.holds(at), holds, "{at:#X}");
        }
    }
}
