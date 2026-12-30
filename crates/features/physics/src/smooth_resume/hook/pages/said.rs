//! What the game says to its pages while a job of theirs stands. A copy of
//! each message is kept, made by the message's own functions, and said in the
//! same order once the job is done.

use std::ptr;
use std::sync::{Mutex, PoisonError};

use engine::process::read_pointer;

use crate::smooth_resume::places::pages::{
    MESSAGE_COPY, MESSAGE_DELETE, MESSAGE_MERGE, MESSAGE_NEW,
};

/// Says something to a page, by what does, the pointer to the message's
/// pointer and where in the game's source it is said.
pub(in crate::smooth_resume::hook) type Say =
    unsafe extern "system-unwind" fn(to: usize, message: usize, place: usize) -> usize;

/// Three functions of a message, for a new one of its kind, for the copying of
/// another into it, and its end, with a one for its memory too.
type New = unsafe extern "system-unwind" fn(message: usize) -> usize;
type Copy = unsafe extern "system-unwind" fn(message: usize, from: usize) -> usize;
type Delete = unsafe extern "system-unwind" fn(message: usize, memory: u32) -> usize;

/// The most kept, far above what comes in the half second a page takes.
const MOST: usize = 256;

struct Kept {
    to: usize,
    /// The function table of `to`, by which it is still what it was.
    table: usize,
    message: usize,
    place: [usize; 3],
}

/// The frame's own thread alone uses it.
static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

pub(super) fn is_any() -> bool {
    !kept().is_empty()
}

/// Keeps a copy of a message for later. Answers whether it could.
///
/// # Safety
///
/// `to`, `message` and `place` are what the game passes as it says something,
/// and `merge` is what the table of every message of its has at
/// `MESSAGE_MERGE`.
pub(super) unsafe fn keep(merge: usize, to: usize, message: usize, place: usize) -> bool {
    if kept().len() >= MOST {
        return false;
    }
    let from = read_pointer(message).filter(|&from| from != 0);
    let table = from.and_then(read_pointer);
    let (Some(from), Some(table), Some(of_to)) = (from, table, read_pointer(to)) else {
        return false;
    };
    if table.checked_add(MESSAGE_MERGE).and_then(read_pointer) != Some(merge) {
        return false;
    }
    // SAFETY: the table of a message, by what it has there, and this place in it has a function of this type.
    let new = unsafe { function::<New>(table, MESSAGE_NEW) };
    // SAFETY: as above.
    let copy = unsafe { function::<Copy>(table, MESSAGE_COPY) };
    // SAFETY: the message's own function, which only makes another.
    let own = unsafe { new(from) };
    if own == 0 {
        return false;
    }
    // SAFETY: two messages of one kind, of which the first is the mod's own.
    unsafe { copy(own, from) };
    // SAFETY: the game reads as many bytes there as it says something.
    let place = unsafe { ptr::with_exposed_provenance::<[usize; 3]>(place).read() };
    kept().push(Kept {
        to,
        table: of_to,
        message: own,
        place,
    });
    true
}

/// Says all that was kept, in the order it came.
///
/// # Safety
///
/// `say` is the game's own function, no job of the pages is under way, and
/// this is the thread the game says things on.
pub(super) unsafe fn say_all(say: Say) {
    if !is_any() {
        return;
    }
    for kept in std::mem::take(&mut *kept()) {
        let table = read_pointer(kept.message).unwrap_or(0);
        let mut message = kept.message;
        // an object that is gone hears nothing any more
        if read_pointer(kept.to) == Some(kept.table) {
            let pointer = (&raw mut message).expose_provenance();
            // SAFETY: the game's own function with a message of the mod's own in the place of the game's, which it may take.
            unsafe {
                say(
                    kept.to,
                    pointer,
                    (&raw const kept.place).expose_provenance(),
                )
            };
        }
        if message != 0 && table != 0 {
            // SAFETY: the table of this message, which has its end first.
            let delete = unsafe { function::<Delete>(table, MESSAGE_DELETE) };
            // SAFETY: the mod's own message, which nobody took.
            unsafe { delete(message, 1) };
        }
    }
}

/// The function at a place of a table.
///
/// # Safety
///
/// The table has a function of the type `F` there.
unsafe fn function<F: std::marker::Copy>(table: usize, at: usize) -> F {
    // SAFETY: by the caller.
    unsafe { ptr::with_exposed_provenance::<F>(table.wrapping_add(at)).read() }
}

fn kept() -> std::sync::MutexGuard<'static, Vec<Kept>> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}
