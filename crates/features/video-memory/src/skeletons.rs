//! Has the skeletons of models that bend, people and birds, share their memory
//! too. Each such model has two of them, 16 KB that took a whole slot of 64 KB.
//! They lie in the blocks of the models' small pieces, the ones with the mark
//! that the card may write to them, so this does nothing without
//! `model_pieces`.

use acevo_core::log::Feature;
use acevo_hook::model_pieces;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("skeletons");

/// Has the skeletons of models that bend share too, once the pieces do.
pub fn install() {
    match model_pieces::share_skeletons() {
        Ok(()) => LOG.info("the skeletons of people and other models that bend share too"),
        Err(error) => LOG.warning(&format!(
            "{error}, so every skeleton of a person or another model that bends still takes 64 KB of video memory"
        )),
    }
}
