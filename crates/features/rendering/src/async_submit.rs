//! A finished frame is some seventy command lists and a picture. The game's
//! own thread hands them to the graphics driver and to the screen, which
//! takes it a millisecond or two of each frame, and only then does it begin
//! the next one. Here a thread of the mod's hands them over, in the same
//! order, while the game goes on.

pub mod hook;
pub mod places;
pub mod round;

use base::log::Feature;

use self::round::News;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/async-submit");

/// Hands the frames over for the game, where the build is one the mod holds
/// the places of.
pub fn install() {
    match hook::install(news) {
        Ok(()) => LOG.info("finished frames go to the graphics card from a thread of their own"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game hands its frames to the graphics card itself"
        )),
    }
}

/// A picture was shown.
fn news(news: News) {
    match news {
        News::Nothing => {}
        News::Trusted => LOG.info("the next frame starts before the last one is on the screen"),
        News::Wrong => LOG.warning(
            "the swap chain's pictures did not go round, so for a while the next frame waits for the last one",
        ),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let totals = hook::totals();
    if totals.pictures > 0 {
        LOG.info(&format!(
            "handed over {} frames, and the next one waited for {} of them",
            totals.pictures, totals.waited
        ));
    }
}
