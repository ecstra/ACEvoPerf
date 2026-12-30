//! Who gives memory back to Windows that lies unused. mimalloc has whatever
//! thread asks for memory do it every few seconds, for all of the game's at
//! once. After a car or a part of the world has gone that takes 5 to 16 ms,
//! and the frame waits where the thread was at work for it.

use std::ffi::c_long;

use libmimalloc_sys as mimalloc;

/// Leaves it to `now` alone. What lies unused stays the game's until then.
pub fn leave_it_to_the_mod() {
    // no time is ever up, and no piece is so large that it goes at once
    for option in [
        mimalloc::mi_option_purge_delay,
        mimalloc::mi_option_arena_purge_immediate_size,
    ] {
        // SAFETY: both options are numbers, which any thread may set at any time.
        unsafe { mimalloc::mi_option_set(option, c_long::MAX) };
    }
}

/// Gives all of it back, on the thread that calls this.
pub fn now() {
    // SAFETY: mimalloc takes this from any thread, and a piece that is taken meanwhile stays as it is.
    unsafe { mimalloc::mi_arenas_purge() };
}

#[cfg(test)]
mod tests {
    use std::ffi::c_void;
    use std::time::Duration;

    use engine::sys::win32::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, VirtualQuery};

    use super::*;

    const MB: usize = 1024 * 1024;

    /// How many of a piece's megabytes take up memory.
    fn there(piece: *const c_void, bytes: usize) -> usize {
        let is_there = |at: &usize| {
            // SAFETY: numbers alone, for which noughts are values.
            let mut about: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            let at = piece.wrapping_byte_add(*at);
            // SAFETY: it takes any address and writes into the room it is given.
            unsafe { VirtualQuery(at, &raw mut about, size_of::<MEMORY_BASIC_INFORMATION>()) };
            about.State == MEM_COMMIT
        };
        (0..bytes).step_by(MB).filter(is_there).count()
    }

    #[test]
    fn unused_memory_goes_back_only_as_the_mod_says_so() {
        // where nobody says otherwise it goes after a thousandth of a second
        // SAFETY: a number any thread may set.
        unsafe { mimalloc::mi_option_set(mimalloc::mi_option_purge_delay, 1) };
        leave_it_to_the_mod();
        // the larger one would go as it is given back
        for bytes in [16 * MB, 40 * MB] {
            // the tests beside this one may take all of it again
            assert!((0..5).any(|_| goes_as_told(bytes)), "all is still there");
        }
    }

    /// Whether any of a piece that lies unused goes as the mod says so, and
    /// none may go before.
    fn goes_as_told(bytes: usize) -> bool {
        // SAFETY: mimalloc takes any size.
        let piece = unsafe { mimalloc::mi_malloc(bytes) };
        // SAFETY: the piece has so many bytes.
        unsafe { piece.cast::<u8>().write_bytes(1, bytes) };
        // SAFETY: it came from mimalloc and nobody has it any more.
        unsafe { mimalloc::mi_free(piece) };
        #[expect(
            clippy::disallowed_methods,
            reason = "the time after which it would go has to pass"
        )]
        std::thread::sleep(Duration::from_millis(50));
        // what a thread does that asks for memory often
        // SAFETY: it takes nothing but a flag.
        unsafe { mimalloc::mi_collect(false) };
        assert_eq!(there(piece, bytes), bytes / MB, "some went by themselves");
        now();
        there(piece, bytes) < bytes / MB
    }
}
