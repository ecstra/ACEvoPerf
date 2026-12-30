//! Has the game's texture streamer serve what is on the screen first. The game
//! ranks a road texture behind the camera above the one under the car, and it
//! promises room that other textures hold. Here the asks of each pass get a
//! rank of the mod's own, by what the graphics card reported, and the room
//! already taken is counted out.

mod drawings;
mod hidden;
pub mod hook;
mod needs;
pub mod places;
pub mod rule;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use base::log::Feature;

use self::hook::{Known, Pass, Policy};
use self::rule::Totals;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("textures/visible-first");

/// The session's totals. One pass runs at a time and no other thread takes
/// the lock before the game exits, so a pass never waits for it.
static TOTALS: Mutex<Totals> = Mutex::new(Totals::new());

static UNREAD_TOLD: AtomicBool = AtomicBool::new(false);

/// Has each pass ask for its order, where the build is one the mod holds the
/// places of.
pub fn install() {
    match hook::install(Policy {
        order,
        took,
        unread,
        known,
    }) {
        Ok(()) => LOG.info(
            "the textures on the screen, the drawings on the road and the videos beside it get their room first, and what nobody sees of the player's car gets its finest detail last",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so textures on the screen may stay blurry while others take their room"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&totals().summary());
}

fn totals() -> MutexGuard<'static, Totals> {
    TOTALS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn order(pass: &Pass) -> Vec<u16> {
    totals().order(pass, Instant::now())
}

/// The folder with all tracks in the game's package.
const TRACKS: &str = r"content\tracks\";

/// What a texture's path says of it.
fn known(path: &str) -> Known {
    if hidden::is_hidden(path) {
        Known::Hidden
    } else if drawings::is_drawing(path) {
        Known::Drawing
    } else if path.to_ascii_lowercase().starts_with(TRACKS) {
        Known::OfATrack
    } else {
        Known::Nothing
    }
}

fn took(time: Duration) {
    totals().took(time);
}

/// A pass whose textures did not read as the mod knows them stays the game's.
fn unread() {
    if !UNREAD_TOLD.swap(true, Ordering::Relaxed) {
        LOG.warning(
            "a pass of the texture streamer could not be read, so it keeps the game's own order",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_tells_the_driver_the_drawings_and_all_else_apart() {
        for (path, says) in [
            (
                r"content\characters\2_suits\suit_2\texture\Suit_2_NM.texture",
                Known::Hidden,
            ),
            (
                r"content\tracks\nurburgring\content\textures\graffiti_general_2.texture",
                Known::Drawing,
            ),
            (
                r"content\tracks\common_assets\textures\flipbooks\led_evo_4096_64f.texture",
                Known::OfATrack,
            ),
            (
                r"CONTENT\TRACKS\NURBURGRING\CONTENT\TEXTURES\ENTRANCE_1.TEXTURE",
                Known::OfATrack,
            ),
            (
                r"content\particles\smoke\smoke_long\smoke_3_10x9.texture",
                Known::Nothing,
            ),
            ("", Known::Nothing),
        ] {
            assert_eq!(known(path), says, "{path}");
        }
    }
}
