//! Keeps a frame from waiting while a texture loads. A loading thread of the
//! game's hands the graphics driver all tiles of a texture in one call, for
//! which the driver keeps a lock, and a frame that needed the driver meanwhile
//! stood still for up to a quarter of a second. Here they go in parts of some
//! half a millisecond each. And what made the slowest of them slow is gone on
//! NVIDIA's cards, where the textures of two kinds of memory took each other's
//! tiles. The ground's heights and the windshields of cars are made of the
//! same kind as nearly all others now.

pub mod hook;
pub mod names;
pub mod parts;
pub mod places;

use base::log::Feature;

use self::hook::Policy;
use self::hook::making::{self, Kinds};
use self::parts::Totals;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("vram/batched-uploads");

/// Counted by the game's loading threads, and read once as the game exits.
static TOTALS: Totals = Totals::new();

/// Has textures placed in parts and made of one kind of memory, where the
/// build is one the mod holds the places of.
pub fn install() {
    let policy = Policy {
        next: parts::next,
        done: |placed| TOTALS.done(placed),
    };
    match hook::install(policy) {
        Ok(()) => LOG.info("textures that load go to the graphics driver in small parts"),
        Err(error) => LOG.warning(&format!(
            "{error}, so a frame may wait for the graphics driver while a texture loads"
        )),
    }
    match making::install() {
        Ok(()) => LOG.info(
            "the ground and the windshields of cars are made of the graphics driver's quick kind",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so the ground and the windshields of cars take the graphics driver long"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&TOTALS.summary());
    if let (Some(kinds), made, refused) = making::made() {
        LOG.info(&line(kinds, made, refused));
    }
}

fn line(kinds: Kinds, made: u32, refused: u32) -> String {
    match kinds {
        Kinds::Two => format!(
            "{made} textures were made of the graphics driver's quick kind, and {refused} it refused"
        ),
        Kinds::One => "the graphics driver is as quick with every kind of texture".to_owned(),
        Kinds::Unable => {
            "every texture was made as the game asks for it, since Direct3D here has no other way"
                .to_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_says_what_became_of_the_kinds() {
        assert_eq!(
            line(Kinds::Two, 74, 1),
            "74 textures were made of the graphics driver's quick kind, and 1 it refused"
        );
        assert_eq!(
            line(Kinds::One, 0, 0),
            "the graphics driver is as quick with every kind of texture"
        );
        assert!(line(Kinds::Unable, 0, 0).ends_with("Direct3D here has no other way"));
    }
}
