//! Takes work off the game's pages, the driving screen, the map and the menus,
//! that changes nothing on them. A frame waits for its page, and on the map of
//! a full server that was 25 ms.
//!
//! - Whenever a part of a page changes or is built, the engine behind them
//!   holds it against some 2,100 rules one by one, though what it is and what
//!   it lies in rule nearly all of them out. Here the rules are sorted once,
//!   so only the few it can have are left, and the engine looks at those
//!   itself.
//! - A text bound to a value that cannot be worked out is set to an empty one
//!   in every frame, and styled and laid out anew for it. The map has one for
//!   each player of the server, in a list nobody has open. Here a text that
//!   is empty stays as it is.
//! - The map and the pause menu read the state of free roam in every frame,
//!   which on a server is another each time, by things they do not show, and
//!   then work out that whole list and every point of the map again. Here
//!   they read it ten times a second and leave those things out.
//! - The frame's own thread takes the whole work on the pages out of the
//!   queue some 12 times a minute, while it waits for something short, and
//!   the frame is 6 to 10 ms longer. Here that is left to a helper.

pub mod hook;
pub mod places;
pub mod rules;

use base::log::Feature;

use self::hook::{Totals, page_job};

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/faster-ui");

/// Stands in front of the search, where the build and the pages' engine are
/// ones the mod holds the places of.
pub fn install() {
    match hook::install() {
        Ok(()) => {
            LOG.info("the pages' styles are searched only among the rules an element can have, texts that stay empty are left alone, and the map reads the state of free roam ten times a second");
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so the menus, the map and the driving screen take as long as without the mod"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let Totals {
        searches,
        rules,
        asked,
        first,
        unread,
        empty,
    } = hook::totals();
    let (left, taken) = page_job::left_and_taken();
    if left > 0 {
        LOG.info(&format!(
            "the work on the pages was left to a helper {left} times by a thread that waited for something else, and none came for it {taken} times"
        ));
    }
    if searches > 0 {
        LOG.info(&format!(
            "{searches} times the styles of a part of a page were searched, and {asked} of {rules} rules were left to the pages' engine, with {first} lists of them that were new and {unread} for a part the mod cannot read, and {empty} times an empty text was left as it was"
        ));
    }
}
