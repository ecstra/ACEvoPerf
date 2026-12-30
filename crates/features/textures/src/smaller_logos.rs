//! Has the logos of the car makers come at once. The vehicle picker shows 26
//! of them, each a file of 1,024 by 1,024 texels and 5 MB, and draws them 96
//! pixels wide on most screens. In free roam, where the texture pool is full,
//! they came up to five seconds late, since each took the graphics driver a
//! tenth of a second and more. Here each is loaded from the level on that is
//! still enough for the largest screens, a sixteenth of it.

pub mod rule;

use base::log::Feature;

use self::rule::Totals;
use crate::shared::making::{self, Cut, Picture, Policy};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("textures/smaller-logos");

/// Counted by the game's loading threads, and read once as the game exits.
static TOTALS: Totals = Totals::new();

/// Has the logos made smaller, where the build is one the mod holds the place
/// of.
pub fn install() {
    let policy = Policy {
        leave_out: |picture| Cut {
            finest: rule::leave_out(picture),
            ..Cut::default()
        },
        left_out,
    };
    match making::install(policy) {
        Ok(()) => {
            LOG.info("the logos of the car makers are loaded no larger than any screen draws them");
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so the vehicle picker may wait some seconds for the logos of the car makers"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    LOG.info(&TOTALS.summary());
}

/// A loading thread makes a logo without so many levels.
fn left_out(picture: &Picture<'_>, cut: Cut) {
    if let Some(line) = TOTALS.count(picture, cut.finest) {
        LOG.info(&line);
    }
}
