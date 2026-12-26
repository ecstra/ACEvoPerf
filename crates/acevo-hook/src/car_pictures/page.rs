//! Whether the driving screen just opened, handed from the game's helper that
//! runs the menu's engine to the game's main loop, which empties the store.

use std::sync::atomic::{AtomicBool, Ordering};

use acevo_sys::game::DRIVING_PAGE;

/// Set as the driving screen has loaded, until the main loop asks.
static OPENED: AtomicBool = AtomicBool::new(false);

/// A page of this address has loaded.
pub(super) fn loaded(address: &[u8]) {
    let drives = address
        .windows(DRIVING_PAGE.len())
        .any(|part| part == DRIVING_PAGE);
    if drives {
        OPENED.store(true, Ordering::Release);
    }
}

/// Whether the driving screen opened since this was last asked.
pub(super) fn opened() -> bool {
    // most frames only look, since a swap takes the line from the other thread
    OPENED.load(Ordering::Relaxed) && OPENED.swap(false, Ordering::Acquire)
}
