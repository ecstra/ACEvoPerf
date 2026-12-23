//! The testbench, which plays the same drive back in the game for each
//! version of the mod. The game records every drive, free roam's too, and
//! leaves only the button away there, so a key asks it for the save. Only the
//! entry crate depends on this one, behind its `diag` feature, so a player
//! build never carries it.

pub mod save_key;

use std::sync::{Mutex, TryLockError};
use std::time::Instant;

use acevo_core::log::Feature;
use acevo_hook::replays::{self, Recording, Wish};
use acevo_hook::window::{self, Key};

use crate::save_key::{News, SaveKey};

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("testbench");

/// The keys that together save the drive.
const KEYS: [Key; 3] = [Key::Control, Key::Shift, Key::F9];

/// The key and the save under way, looked at by the game's thread alone, so
/// the lock is never waited on.
static KEY: Mutex<SaveKey> = Mutex::new(SaveKey::new());

/// Watches the key, where the build is one the mod holds the places of.
pub fn install() {
    match replays::install(step) {
        Ok(()) => {
            LOG.info("Ctrl+Shift+F9 has the game save this drive as a replay, in free roam too");
        }
        Err(error) => LOG.warning(&format!("{error}, so no drive can be saved")),
    }
}

/// Once a frame, on the game's own thread.
fn step(recording: &Recording) -> Wish {
    let mut key = match KEY.try_lock() {
        Ok(key) => key,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return Wish::Nothing,
    };
    let (wish, news) = key.step(Instant::now(), window::keys_held(&KEYS), recording);
    drop(key);
    if let Some(news) = news {
        tell(news);
    }
    wish
}

fn tell(news: News) {
    match news {
        News::Asked { seconds } => LOG.info(&format!(
            "asking the game to save the last {seconds:.0} s as a replay"
        )),
        News::NothingRecorded => {
            LOG.warning("the game has recorded nothing here, so there is nothing to save");
        }
        News::AlreadyAsked => {
            LOG.info("the game has a replay of its own to save, so this key press is left out");
        }
        News::TakenUp => {
            LOG.info("the game took the save up, and its own log says whether it was written");
        }
        News::TakenBack => LOG.warning(
            "the game did not save the replay in 5 s, so the mod takes the save back, and the game's own log says why",
        ),
    }
}
