//! Has the depth and the sun's shadows share corners. Each triangle of the
//! game's plants has a tangent of its own, so neighbours share no corner and
//! the card works out more than twice as many as there are places. Only the
//! light needs the tangent. So each model gets a second list of corners here,
//! by which everything that only draws depth goes.

pub mod sharing;
pub mod totals;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use acevo_core::log::Feature;
use acevo_hook::model_lists::{self, Sharing};

use self::totals::Totals;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/vertex-reuse");

/// Taken for a moment by the game's threads that load models, behind the work
/// itself.
static TOTALS: Mutex<Totals> = Mutex::new(Totals::new());

/// Has the models share their corners, where the build is one the mod holds
/// the places of.
pub fn install() {
    let sharing = Sharing {
        share: |model| {
            let start = Instant::now();
            let second = sharing::share(model);
            let bytes = second
                .as_ref()
                .and_then(|second| u64::try_from(size_of_val(&second[..])).ok());
            totals().looked(bytes, start.elapsed());
            second
        },
        gone: |bytes| totals().gone(bytes),
    };
    match model_lists::install_sharing(sharing) {
        Ok(()) => LOG.info("the depth and the sun's shadows share the corners of a model"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the depth and the sun's shadows work out each corner of a plant several times"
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
