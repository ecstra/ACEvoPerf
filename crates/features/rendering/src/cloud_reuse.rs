//! Keeps the clouds as the camera changes. The game draws a small part of
//! them in each frame, but all of them in each of the 32 frames behind a
//! change of the camera, which took some 11 ms more a frame. They lie in a map
//! of the whole sky, so from the seat to behind the car it is still right, and
//! to elsewhere three frames are enough.

pub mod hook;
pub mod places;
pub mod redraw;

use std::sync::{Mutex, MutexGuard, TryLockError};

use base::log::Feature;

use self::hook::Policy;
use self::redraw::{Answer, News, Redraw, Scene};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/cloud-reuse");

/// How many changes of the camera have a line of their own.
const TOLD: u64 = 40;

/// Looked at by the one thread that records the clouds, and read once as the
/// game exits.
static REDRAW: Mutex<Redraw> = Mutex::new(Redraw::new());

/// Looks after the clouds, where the build is one the mod holds the places
/// of.
pub fn install() {
    match hook::install(Policy { frame }) {
        Ok(()) => LOG.info("the clouds are kept as the camera changes"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game draws all clouds in 32 frames at each change of the camera"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(summary) = redraw().and_then(|redraw| redraw.summary()) {
        LOG.info(&summary);
    }
}

fn frame(scene: &Scene, cut: bool) -> Option<Answer> {
    let mut redraw = redraw()?;
    let (answer, news) = redraw.frame(scene, cut);
    let told = redraw.kept + redraw.drawn;
    drop(redraw);
    if let Some(news) = news
        && told <= TOLD
    {
        LOG.info(&line(&news));
    }
    Some(answer)
}

fn line(news: &News) -> String {
    let went = match news.went {
        Some(went) => format!("the camera went {went:.1} m"),
        None => "the camera is there for the first time".to_owned(),
    };
    match news.answer {
        Answer::Keep => format!("{went}, so the clouds stay"),
        Answer::Whole(frames) => {
            format!("{went}, or its light changed, so the clouds are drawn anew in {frames} frames")
        }
    }
}

/// The lock, or nothing where another thread holds it right now.
fn redraw() -> Option<MutexGuard<'static, Redraw>> {
    match REDRAW.try_lock() {
        Ok(redraw) => Some(redraw),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}
