//! Has the small pieces of the game's models share their memory. Each vertex
//! and index buffer took whole slots of 64 KB, so in free roam 714 MB held
//! 435 MB of data and the game's budget for models ran full while a good part
//! of it was empty. Here the ones up to 256 KB lie side by side in blocks of
//! 4 MB. Those of models that bend, people and birds, carry the mark that the
//! card may write to them and lie in blocks with that mark.
//!
//! The skeletons of models that bend share their memory too. Each such model
//! has two of them, 16 KB that took a whole slot of 64 KB. They lie in the
//! blocks of the small pieces, the ones with that mark, so they are left alone
//! where the pieces could not be installed.

mod places;

use std::sync::{Mutex, MutexGuard, PoisonError};

use acevo_core::log::Feature;
use acevo_hook::model_pieces::{self, Block, Found, Home, Memory, Place, Policy};

use self::places::Places;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("vram/mesh-packing");

/// Every block and what lies in it. The game's loading threads and the one
/// that frees models take the lock for the search alone, and no call into the
/// game or Direct3D is made while it is held.
static PLACES: Mutex<Places<Block>> = Mutex::new(Places::new());

/// Has the pieces share, where the build is one the mod holds the places of.
pub fn install() {
    match model_pieces::install(Policy { find, add, gone }) {
        Ok(()) => {
            LOG.info("small pieces of models share their memory");
            share_skeletons();
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so every small piece of a model still takes 64 KB of video memory"
        )),
    }
}

/// Has the skeletons of models that bend share too, once the pieces do.
fn share_skeletons() {
    match model_pieces::share_skeletons() {
        Ok(()) => LOG.info("the skeletons of people and other models that bend share too"),
        Err(error) => LOG.warning(&format!(
            "{error}, so every skeleton of a person or another model that bends still takes 64 KB of video memory"
        )),
    }
}

/// Writes the session's best, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&places().most().summary());
}

fn places() -> MutexGuard<'static, Places<Block>> {
    PLACES.lock().unwrap_or_else(PoisonError::into_inner)
}

fn find(home: Home, bytes: u64) -> Found<Block> {
    places().find(home, bytes)
}

fn add(home: Home, bytes: u64, block: Block) -> Option<Place<Block>> {
    places().add(home, bytes, block)
}

fn gone(memory: Memory, at: u32) -> Option<Block> {
    places().gone(|block| block.memory() == memory, at)
}
