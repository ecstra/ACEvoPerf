//! Applies the experiment file at setup, before the game makes its pools.
//! It only calls into the game, so a launch of the game proves it, not a
//! unit test.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use game::pools;

use crate::record::LOG;
use crate::record::experiment::{self, Experiment};

/// The experiment file's name, in the development build's home folder.
const FILE: &str = "acevo_experiment.txt";

/// Reads the experiment file in `folder`, the development build's home,
/// and applies it. A missing file applies nothing.
pub fn apply(folder: &Path) {
    let experiment = match fs::read_to_string(folder.join(FILE)) {
        Ok(text) => experiment::parse(&text),
        Err(error) if error.kind() == ErrorKind::NotFound => Experiment::default(),
        Err(error) => {
            LOG.warning(&format!(
                "{FILE} could not be read, {error}, so the launch changes nothing"
            ));
            return;
        }
    };
    LOG.info(&experiment.describe());
    if let Some(size) = experiment.tile_pool_mb {
        match pools::set_tile_pool_mb(size) {
            Ok(()) => LOG.info(&format!(
                "experiment: the game's tile_pool_mb setting is {size}, so it makes its tile pool at that size"
            )),
            Err(error) => LOG.warning(&format!(
                "experiment: {error}, so the tile pool keeps the game's own size"
            )),
        }
    }
}
