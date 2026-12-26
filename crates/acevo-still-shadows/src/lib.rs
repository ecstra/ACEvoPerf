//! Keeps the sun's shadows of what stands still (BUILD-051). The game drew
//! every road, house and tree into three pictures of the sun's shadows in
//! every frame, which took the graphics card up to 1.3 ms. Now each picture
//! is drawn anew every third or every sixth frame, or as soon as the camera
//! or the light ask for it, and what moves is drawn into it in every frame.

#[cfg(test)]
mod frames;
pub mod rule;
pub mod shader;

use std::sync::{Mutex, MutexGuard, PoisonError};

use acevo_core::log::Feature;
use acevo_hook::still_shadows::{self, News, Policy};

use crate::rule::Turns;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("still-shadows");

/// Held for a moment by the game's own thread as it places a picture, and by
/// one that tells news.
static TURNS: Mutex<Turns> = Mutex::new(Turns::new());

/// Has the shadows of what stands still kept, where the build is one the mod
/// holds the places of.
pub fn install() {
    let policy = Policy {
        choose: |look| turns().choose(look),
        news: hear,
    };
    match still_shadows::install(shader::TOGETHER, policy) {
        Ok(()) => LOG.info("the sun's shadows of what stands still are to be kept"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game draws all of the sun's shadows in every frame"
        )),
    }
}

/// Called on the game's own threads, a line at most and that rarely.
fn hear(news: News) {
    match news {
        News::Ready {
            pictures,
            size,
            bytes,
        } => LOG.info(&format!(
            "the sun's shadows of what stands still are kept in {pictures} pictures of {size} by {size}, {} MB on the card",
            bytes >> 20
        )),
        News::Unfit(why) => {
            if turns().tells(why) {
                LOG.info(&format!(
                    "{why}, so the game draws all of these shadows in every frame while that is so"
                ));
            }
        }
        News::Stopped(why) => LOG.warning(&format!(
            "{why}, so the game draws all of the sun's shadows in every frame from here on"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(summary) = turns().summary() {
        LOG.info(&summary);
    }
}

fn turns() -> MutexGuard<'static, Turns> {
    TURNS.lock().unwrap_or_else(PoisonError::into_inner)
}
