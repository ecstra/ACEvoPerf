//! Leaves the triangles nobody can see out of the game's depth passes and of
//! its main one. A tree with one leaf in view was drawn whole in both, all of
//! its corners placed and thrown away. A check of our own on the graphics card
//! draws first what showed in the frame before, then holds every other
//! triangle against the depth this very frame has so far, and draws the ones
//! that may show. The main pass draws the same ones again. Houses and all else
//! that stands once go the same way.

pub mod boxes;
pub mod shader;
pub mod tally;

use std::sync::LazyLock;
use std::time::Instant;

use acevo_core::log::Feature;
use acevo_hook::model_lists::{self, Around, Boxing, Model};
use acevo_hook::visible_triangles::{self, News};

use self::tally::Tally;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/triangle-culling");

static TALLY: LazyLock<Tally> = LazyLock::new(Tally::default);

static BOXES: LazyLock<boxes::Totals> = LazyLock::new(boxes::Totals::default);

/// Puts the check in place, where the build is one the mod holds the places
/// of.
pub fn install() {
    match visible_triangles::install(shader::CHECK, hear) {
        Ok(()) => LOG.info(
            "the game's depth and main drawing steps are to leave out the triangles hidden in the same frame",
        ),
        Err(error) => {
            LOG.warning(&format!("{error}, so the game draws hidden triangles too"));
            return;
        }
    }
    let boxing = Boxing {
        short: timed,
        long: timed,
        gone: |bytes| BOXES.gone(bytes),
    };
    if let Err(error) = model_lists::install_boxing(boxing) {
        LOG.warning(&format!(
            "{error}, so the check asks every triangle and never 32 at once"
        ));
    }
}

/// The boxes of a model the game loads, on its own thread.
fn timed<Number: Copy + Into<u32>>(model: &Model<Number>) -> Option<Vec<Around>> {
    let start = Instant::now();
    let boxes = boxes::around(model);
    BOXES.looked(boxes.as_deref(), start.elapsed());
    boxes
}

/// Called on the game's own threads, a line at most and that rarely.
fn hear(news: News) {
    match news {
        News::Ready(bytes) => LOG.info(&format!(
            "the check of single triangles is ready for a view and holds {} MB on the card for it",
            bytes >> 20
        )),
        News::Draws(view) => {
            if let Some(line) = TALLY.draws(&view) {
                LOG.info(&line);
            }
        }
        News::Did(totals) => TALLY.add(&totals),
        News::Rests(rest) => {
            if let Some(line) = TALLY.rests(rest) {
                LOG.info(line);
            }
        }
        News::Stopped(why) => LOG.warning(&format!(
            "{why}, so the game draws the hidden triangles of a view too from here on"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&TALLY.summary());
    if let Some(houses) = TALLY.summary_of_houses() {
        LOG.info(&houses);
    }
    if let Some(boxes) = TALLY.summary_of_boxes() {
        LOG.info(&boxes);
    }
    LOG.info(&BOXES.summary());
}
