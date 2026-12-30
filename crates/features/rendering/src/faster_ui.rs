//! Finds the styles of the game's pages faster, the driving screen, the map
//! and the menus. Whenever anything on a page moves or a page is built, the
//! engine behind them holds each element against some 2,100 rules one by one,
//! though what the element is and what it lies in rule nearly all of them out.
//! It took most of the time of a page, on the map of a full server so much
//! that it ran at 33 frames a second. Here the rules are sorted once, so only
//! the few an element can have are left, and the engine looks at those
//! itself. So every page looks as it did.

pub mod hook;
pub mod places;
pub mod rules;

use base::log::Feature;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("rendering/faster-ui");

/// Stands in front of the search, where the build and the pages' engine are
/// ones the mod holds the places of.
pub fn install() {
    match hook::install() {
        Ok(()) => {
            LOG.info("the pages' styles are searched only among the rules an element can have");
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so the menus, the map and the driving screen take as long as without the mod"
        )),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    let [lists, rules, asked] = hook::counts();
    if lists > 0 {
        LOG.info(&format!(
            "{lists} lists of style rules were gone through, and {asked} of their {rules} rules were left to the pages' engine"
        ));
    }
}
