//! Who gives memory back to Windows that lies unused, and how. mimalloc has
//! whatever thread asks for memory do it every few seconds, for all of the
//! game's at once. After a car or a part of the world has gone that takes 5
//! to 35 ms, and the frame waits where the thread was at work for it. On a
//! thread of its own it would be no better. Windows lets nobody else at the
//! memory of a process meanwhile, and one that gives back piece after piece
//! leaves the others no gap. So here it goes in small bites with a pause
//! behind each.

use std::cell::Cell;
use std::ffi::{c_int, c_long, c_void};
use std::mem::transmute;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use engine::import_calls::Import;
use engine::patch::Image;
use engine::process::{module_at, modules};
use engine::sys::win32::MEM_DECOMMIT;
use libmimalloc_sys as mimalloc;

use super::GameMemoryError;

const KERNEL: &str = "kernel32.dll";

/// The most that goes back at once, in bytes. Windows takes some 50
/// microseconds for it.
const BITE: usize = 256 * 1024;

/// How long the others get behind each, at least.
const PAUSE: Duration = Duration::from_micros(200);

/// Windows' `VirtualFree`.
type Free = unsafe extern "system" fn(at: *mut c_void, bytes: usize, kind: u32) -> c_int;

/// Set before any call comes to the mod.
static FREE: OnceLock<Free> = OnceLock::new();

thread_local! {
    /// Whether this thread is in `now`.
    static GIVES: Cell<bool> = const { Cell::new(false) };
}

/// Leaves it to `now` alone. What lies unused stays the game's until then.
pub fn leave_it_to_the_mod() -> Result<(), GameMemoryError> {
    // mimalloc is a part of the mod, so its calls go through the mod's imports
    let own = module_at((leave_it_to_the_mod as fn() -> _) as usize);
    let own = own.ok_or(GameMemoryError::NoImage)?;
    let loaded = modules();
    let library = loaded.iter().find(|library| library.base == own.base);
    let image = Image::of(library.ok_or(GameMemoryError::NoImage)?);
    let free = Import::find(image, KERNEL, c"VirtualFree")?.ok_or(GameMemoryError::NotImported)?;
    // SAFETY: kernel32 exports this address as VirtualFree, which has this shape.
    let windows = unsafe { transmute::<*mut c_void, Free>(free.held()) };
    if FREE.set(windows).is_err() {
        return Err(GameMemoryError::AlreadyTaken);
    }
    free.point((on_free as Free) as *mut c_void)?;
    // no time is ever up, and no piece is so large that it goes at once
    for option in [
        mimalloc::mi_option_purge_delay,
        mimalloc::mi_option_arena_purge_immediate_size,
    ] {
        // SAFETY: both options are numbers, which any thread may set at any time.
        unsafe { mimalloc::mi_option_set(option, c_long::MAX) };
    }
    Ok(())
}

/// Gives all of it back, on the thread that calls this, which takes a second
/// for some 500 MB.
pub fn now() {
    GIVES.set(true);
    // SAFETY: mimalloc takes this from any thread, and a piece that is taken meanwhile stays as it is.
    unsafe { mimalloc::mi_arenas_purge() };
    GIVES.set(false);
}

// #[gamma::skip(reason = "whether it goes at once or in bites shows only in how long others wait, and the tests below have the rules for both")]
unsafe extern "system" fn on_free(at: *mut c_void, bytes: usize, kind: u32) -> c_int {
    let Some(&free) = FREE.get() else { return 0 };
    if !goes_in_bites(kind, GIVES.get()) {
        // SAFETY: Windows' own function with what the mod passed.
        return unsafe { free(at, bytes, kind) };
    }
    c_int::from(each_bite(bytes, |offset, bite| {
        // SAFETY: a part of what the mod passed, which may go in parts as well as at once.
        let done = unsafe { free(at.wrapping_byte_add(offset), bite, kind) };
        pause();
        done != 0
    }))
}

/// Whether a call is `now`'s and leaves the addresses to the game, which is
/// all that may go in parts.
fn goes_in_bites(kind: u32, gives: bool) -> bool {
    gives && kind == MEM_DECOMMIT
}

/// Hands `give` each bite of so many bytes, where it starts and how long it
/// is, until one does not go. Answers whether all went.
fn each_bite(bytes: usize, mut give: impl FnMut(usize, usize) -> bool) -> bool {
    (0..bytes)
        .step_by(BITE)
        .all(|offset| give(offset, BITE.min(bytes.saturating_sub(offset))))
}

// #[gamma::skip(reason = "it only lets time pass, which no test can see for sure")]
fn pause() {
    #[expect(
        clippy::disallowed_methods,
        reason = "the thread is the mod's own and has nothing else to do"
    )]
    thread::sleep(PAUSE);
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    use engine::sys::win32::{MEM_COMMIT, MEM_RELEASE, MEMORY_BASIC_INFORMATION, VirtualQuery};

    use super::*;

    const MB: usize = 1024 * 1024;

    /// How many of a piece's megabytes take up memory, by the last page of
    /// each, which is in no first bite.
    fn there(piece: *const c_void, bytes: usize) -> usize {
        let is_there = |at: &usize| {
            // SAFETY: numbers alone, for which noughts are values.
            let mut about: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            let at = piece.wrapping_byte_add(*at + MB - 4096);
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
        leave_it_to_the_mod().unwrap();
        // the larger one would go as it is given back
        for bytes in [16 * MB, 40 * MB] {
            // the tests beside this one may take all of it again
            assert!((0..5).any(|_| goes_as_told(bytes)), "all is still there");
        }
        // a second time there is nothing left to take over
        assert!(leave_it_to_the_mod().is_err());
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
        thread::sleep(Duration::from_millis(50));
        // what a thread does that asks for memory often
        // SAFETY: it takes nothing but a flag.
        unsafe { mimalloc::mi_collect(false) };
        assert_eq!(there(piece, bytes), bytes / MB, "some went by themselves");
        now();
        there(piece, bytes) < bytes / MB
    }

    /// What the threads below go by.
    #[derive(Default)]
    struct Signs {
        /// Whether a frame counts.
        counts: AtomicBool,
        stop: AtomicBool,
    }

    /// Works as a thread of the game's does in each frame, with one large
    /// piece and many small ones, until told to stop. Answers the longest that
    /// took in a frame that counts, in milliseconds.
    fn longest_work(large: usize, signs: &Signs) -> f64 {
        let mut longest = 0.0_f64;
        while !signs.stop.load(Ordering::Relaxed) {
            let counts = signs.counts.load(Ordering::Relaxed);
            let start = Instant::now();
            let pieces = (0..300).map(|each| 300 + each * 20).chain([large]);
            let pieces: Vec<_> = pieces.map(touched).collect();
            for piece in pieces {
                // SAFETY: it came from mimalloc and nobody has it any more.
                unsafe { mimalloc::mi_free(piece) };
            }
            if counts {
                longest = longest.max(start.elapsed().as_secs_f64() * 1_000.0);
            }
            wait(4);
        }
        longest
    }

    fn touched(bytes: usize) -> *mut c_void {
        // SAFETY: mimalloc takes any size.
        let piece = unsafe { mimalloc::mi_malloc(bytes) };
        for at in (0..bytes).step_by(4096) {
            // SAFETY: a byte of the piece.
            unsafe { piece.cast::<u8>().wrapping_add(at).write_volatile(1) };
        }
        piece
    }

    fn wait(millis: u64) {
        #[expect(clippy::disallowed_methods, reason = "a frame has its pace")]
        thread::sleep(Duration::from_millis(millis));
    }

    /// Runs 14 such threads while the memory of some cars, 800 MB, comes and
    /// goes a few times. Answers the longest that one of a frame's works took
    /// from where the memory lay unused, for the one with 8 MB in each frame,
    /// as the ground has it, and for the others.
    fn longest_frame(gives: impl Fn()) -> [f64; 2] {
        let signs = Signs::default();
        thread::scope(|scope| {
            let signs = &signs;
            let start = |large| scope.spawn(move || longest_work(large, signs));
            let ground = start(8 * MB);
            let others: Vec<_> = (0..13).map(|_| start(MB / 4)).collect();
            for _ in 0..5 {
                let cars: Vec<_> = (0..1_800).map(|each| touched(4_096 + each * 511)).collect();
                for piece in cars {
                    // SAFETY: as above.
                    unsafe { mimalloc::mi_free(piece) };
                }
                signs.counts.store(true, Ordering::Relaxed);
                gives();
                wait(300);
                signs.counts.store(false, Ordering::Relaxed);
                wait(50);
            }
            signs.stop.store(true, Ordering::Relaxed);
            let others = others.into_iter().map(|work| work.join().unwrap());
            [ground.join().unwrap(), others.fold(0.0, f64::max)]
        })
    }

    #[test]
    #[ignore = "takes some 10 s of all processors and says how long, run by hand with --ignored"]
    #[expect(clippy::print_stdout, reason = "what a run by hand is for")]
    fn nobody_waits_long_while_memory_goes_back() {
        // SAFETY: a number any thread may set.
        unsafe { mimalloc::mi_option_set(mimalloc::mi_option_purge_delay, 25) };
        let own_way = longest_frame(|| {});
        leave_it_to_the_mod().unwrap();
        let calm = longest_frame(|| {});
        let at_once = longest_frame(|| {
            // SAFETY: as in `now`, without the bites.
            unsafe { mimalloc::mi_arenas_purge() };
        });
        let bites = longest_frame(now);
        println!("the longest work of a frame, with 8 MB and with little");
        println!("  nothing goes back                 {calm:.1?} ms");
        println!("  as mimalloc does it by itself     {own_way:.1?} ms");
        println!("  all at once on another thread     {at_once:.1?} ms");
        println!("  in bites on another thread        {bites:.1?} ms");
        assert!(bites.iter().all(|longest| *longest < 5.0));
    }

    #[test]
    fn each_byte_is_in_one_bite() {
        let all = |bytes| {
            let mut bites = Vec::new();
            assert!(each_bite(bytes, |offset, bite| {
                bites.push((offset, bite));
                true
            }));
            bites
        };
        assert_eq!(all(0), []);
        assert_eq!(all(4096), [(0, 4096)]);
        assert_eq!(all(BITE), [(0, BITE)]);
        assert_eq!(
            all(2 * BITE + 4096),
            [(0, BITE), (BITE, BITE), (2 * BITE, 4096)]
        );
    }

    #[test]
    fn it_ends_with_the_first_bite_that_does_not_go() {
        let mut asked = 0;
        assert!(!each_bite(4 * BITE, |offset, _| {
            asked += 1;
            offset < BITE
        }));
        assert_eq!(asked, 2);
    }

    #[test]
    fn only_what_is_given_back_goes_in_bites() {
        assert!(goes_in_bites(MEM_DECOMMIT, true));
        assert!(!goes_in_bites(MEM_DECOMMIT, false));
        // the addresses go too, which Windows only does for all at once
        assert!(!goes_in_bites(MEM_RELEASE, true));
    }
}
