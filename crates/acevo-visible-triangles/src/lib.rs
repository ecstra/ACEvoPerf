//! Leaves the triangles nobody can see out of the game's main drawing step
//! (BUILD-043). A tree with one leaf in view was drawn whole, all of its
//! corners placed and thrown away. Between the depth pass and the main one a
//! check of our own on the graphics card holds each triangle against the depth
//! this very frame has drawn, and the main pass draws the ones that may show.

pub mod shader;
pub mod tally;

use std::sync::LazyLock;

use acevo_core::log::Feature;
use acevo_hook::visible_triangles::{self, News};

use crate::tally::Tally;

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("visible-triangles");

static TALLY: LazyLock<Tally> = LazyLock::new(Tally::default);

/// Puts the check in place, where the build is one the mod holds the places
/// of.
pub fn install() {
    match visible_triangles::install(shader::CHECK, hear) {
        Ok(()) => LOG.info(
            "the game's main drawing step is to leave out the triangles hidden in the same frame",
        ),
        Err(error) => LOG.warning(&format!("{error}, so the game draws hidden triangles too")),
    }
}

/// Called on the game's own threads, a line at most and that rarely.
fn hear(news: News) {
    match news {
        News::Ready(bytes) => LOG.info(&format!(
            "the check of single triangles is ready and holds {} MB on the card",
            bytes >> 20
        )),
        News::Did(totals) => {
            if let Some(line) = TALLY.add(&totals) {
                LOG.info(line);
            }
        }
        News::Stopped(why) => LOG.warning(&format!(
            "{why}, so the game draws hidden triangles too from here on"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&TALLY.summary());
}
