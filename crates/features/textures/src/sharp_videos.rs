//! Has the screens beside the road show their videos sharp. A video is a
//! sheet with all of its pictures side by side, in several sizes. The game
//! picks the size by how large the whole sheet would be on the screen and
//! not the one picture it shows, so a big screen right before the car showed
//! a picture of 64 by 64 texels where one of 256 was loaded. Here a sheet is
//! made in its finest size alone.

pub mod rule;

use base::log::Feature;

use crate::shared::making::{self, Policy};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("textures/sharp-videos");

/// Has the sheets made in one size, where the build is one the mod holds the
/// place of.
pub fn install() {
    let policy = Policy {
        leave_out: rule::leave_out,
        left_out: |picture, _| LOG.info(&rule::line(picture)),
    };
    match making::install(policy) {
        Ok(()) => LOG.info("the videos on the screens beside the road show their finest size"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the videos on the screens beside the road stay blurry"
        )),
    }
}
