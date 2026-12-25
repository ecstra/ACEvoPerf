//! What one of the game's threads is in the middle of, and the calls that
//! led there. A development build looks now and then to name what a long
//! frame is spent on (BUG-028).
//!
//! The thread stands still only while its registers and its stack are
//! copied. It may hold any lock then, so nothing else is called meanwhile.
//! The calls are worked out from the copy once it runs again.

use std::fmt;
use std::ptr;
use std::time::{Duration, Instant};

use acevo_sys::win32::{
    CONTEXT, CONTEXT_FULL_AMD64, CloseHandle, GetCurrentThreadId, GetCurrentThreadStackLimits,
    GetThreadContext, HANDLE, OpenThread, ResumeThread, RtlLookupFunctionEntry, RtlVirtualUnwind,
    SuspendThread, THREAD_GET_CONTEXT, THREAD_SUSPEND_RESUME,
};

/// The most of a stack that is copied, in bytes. What lies deeper is left
/// out, and the calls end there.
const MOST: usize = 256 * 1_024;

/// The most calls that are followed.
const DEEPEST: usize = 64;

/// The words of a stack, which Windows wants at every sixteenth byte.
const WORD: usize = size_of::<u128>();

/// One thread of the game.
pub struct Watched {
    handle: HANDLE,
    /// The lowest and the highest address of its stack.
    low: usize,
    high: usize,
}

// SAFETY: a handle is a number that any thread may use, and the two addresses are only compared.
unsafe impl Send for Watched {}

// SAFETY: as above, and Windows takes calls on one handle from any thread.
unsafe impl Sync for Watched {}

impl fmt::Debug for Watched {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Watched")
            .field("low", &self.low)
            .field("high", &self.high)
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
    let (mut low, mut high) = (0, 0);
    // SAFETY: both places outlive the call, which writes one address into each.
    unsafe { GetCurrentThreadStackLimits(&raw mut low, &raw mut high) };
    // SAFETY: the call takes nothing and answers a number.
    let id = unsafe { GetCurrentThreadId() };
    // SAFETY: OpenThread takes plain values and answers a handle or null.
    let handle = unsafe { OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT, 0, id) };
    (!handle.is_null() && low < high).then_some(Watched { handle, low, high })
}

impl Watched {
    /// Room for this thread.
    pub fn room(&self) -> Room {
        // SAFETY: a context is numbers alone, for which zeros are values.
        let registers = Box::new(Registers(unsafe { std::mem::zeroed() }));
        let bytes = self.high.saturating_sub(self.low);
        Room {
            registers,
            stack: vec![0; bytes.div_ceil(WORD)],
        }
    }

    /// Puts the address the thread is at into `calls`, and behind it those
    /// that each call goes back to, the innermost first. Gives how long the
    /// thread stood still for it, or none where it could not be looked at.
    /// Never call it on the thread itself.
    pub fn calls(&self, room: &mut Room, calls: &mut Vec<usize>) -> Option<Duration> {
        calls.clear();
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
        walk(&mut room.registers.0, copied?, calls);
        Some(held)
    }

    /// Copies the stack from where the thread is, each byte to the place it
    /// has in the stack.
    fn copy(&self, room: &mut Room) -> Option<Copied> {
        let from = usize::try_from(room.registers.0.Rsp).ok()?;
        // a thread that runs on a stack of another kind is left alone
        if from < self.low || from >= self.high {
            return None;
        }
        let to = self.high.min(from.checked_add(MOST)?);
        let into = from.checked_sub(self.low)?;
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

/// Follows the calls in the copy, frame by frame, as Windows itself does it
/// for an exception.
fn walk(registers: &mut CONTEXT, stack: Copied, calls: &mut Vec<usize>) {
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
            return;
        };
        let known = usize::try_from(registers.Rsp).is_ok_and(|top| stack.holds(top));
        if at == 0 || !known {
            return;
        }
        calls.push(at);
        if !step_out(registers) {
            return;
        }
    }
}

/// Takes the registers back to what they are after the frame's return.
fn step_out(registers: &mut CONTEXT) -> bool {
    let mut base = 0;
    // SAFETY: the call takes any address, writes the base it finds and takes no table of past answers.
    let entry = unsafe { RtlLookupFunctionEntry(registers.Rip, &raw mut base, ptr::null_mut()) };
    if entry.is_null() {
        // a function that keeps nothing on the stack has its way back on top
        let Ok(top) = usize::try_from(registers.Rsp) else {
            return false;
        };
        // SAFETY: the caller checked that a whole address can be read there, in the copy.
        registers.Rip = unsafe { ptr::with_exposed_provenance::<u64>(top).read() };
        registers.Rsp = registers.Rsp.saturating_add(8);
        return true;
    }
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
    true
}

#[cfg(test)]
mod tests {
    use std::hint::black_box;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc;
    use std::thread;

    use super::*;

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
