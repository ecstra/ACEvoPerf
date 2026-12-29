//! What the player has to know now, in a message box. A box waits until the
//! player closes it, so it comes from a thread of the mod's own and the game
//! goes on meanwhile. It only starts the thread and shows the box, so a launch
//! proves it.

use std::sync::OnceLock;
use std::thread::{self, JoinHandle};

use acevo_core::unsupported::TITLE;
use acevo_hook::dialog;

use crate::MOD;

/// The thread that tells the player, which ends once the box is closed. A
/// start has one thing to tell at most.
static TELLER: OnceLock<JoinHandle<()>> = OnceLock::new();

/// Has `work` run on a thread that may wait for the player. Returns at once.
pub(crate) fn aside(work: impl FnOnce() + Send + 'static) {
    let spawned = thread::Builder::new()
        .name("acevo notice".to_owned())
        .spawn(work);
    match spawned {
        Ok(thread) => {
            if TELLER.set(thread).is_err() {
                MOD.warning("the player was already being told something else");
            }
        }
        Err(error) => MOD.warning(&format!("the player could not be told, {error}")),
    }
}

/// Shows the box and returns once the player closes it.
pub(crate) fn show(text: &str) {
    dialog::show_information(TITLE, text);
}
