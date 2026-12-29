//! What the player has to know now, in a message box, each from a thread of
//! the mod's own. One on the game's thread would hand the game its window's
//! messages in the middle of its own call. It only starts the thread and shows
//! the box, so a launch proves it.

use std::sync::OnceLock;
use std::thread::{self, JoinHandle};

use acevo_core::unsupported::TITLE;
use acevo_hook::dialog;

use crate::MOD;

/// The thread that tells the player while the game goes on, which ends once
/// the box is closed.
static TELLER: OnceLock<JoinHandle<()>> = OnceLock::new();

/// Has `work` run on a thread that may wait for the player. Returns at once.
pub(crate) fn aside(work: impl FnOnce() + Send + 'static) {
    if let Some(thread) = spawn(work)
        && TELLER.set(thread).is_err()
    {
        MOD.warning("the player was already being told something else");
    }
}

/// Shows the box and has the game wait until the player closes it. That is
/// only for the start, before the game has asked for anything.
pub(crate) fn wait(text: String) {
    dialog::keep_windows_clear();
    if let Some(thread) = spawn(move || show(&text))
        && thread.join().is_err()
    {
        MOD.warning("the message to the player broke off");
    }
}

/// Shows the box and returns once the player closes it.
pub(crate) fn show(text: &str) {
    dialog::show_information(TITLE, text);
}

fn spawn(work: impl FnOnce() + Send + 'static) -> Option<JoinHandle<()>> {
    let thread = thread::Builder::new().name("acevo notice".to_owned());
    match thread.spawn(work) {
        Ok(thread) => Some(thread),
        Err(error) => {
            MOD.warning(&format!("the player could not be told, {error}"));
            None
        }
    }
}
