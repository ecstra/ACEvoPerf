//! Applies the experiment file at setup, before the game makes its pools
//! or asks DirectStorage for its factory. It only calls into the game and
//! DirectStorage, so a launch of the game proves it, not a unit test.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use acevo_core::log;
use acevo_hook::dstorage::{Core, DStorageConfiguration1};
use acevo_hook::pools;

use crate::experiment::{self, Experiment};

/// The experiment file's name, in the game folder.
const FILE: &str = "acevo_experiment.txt";

/// Reads the experiment file in `folder` and applies it. A missing file
/// applies nothing.
pub fn apply(folder: &Path, core: &Core) {
    let experiment = match fs::read_to_string(folder.join(FILE)) {
        Ok(text) => experiment::parse(&text),
        Err(error) if error.kind() == ErrorKind::NotFound => Experiment::default(),
        Err(error) => {
            log::line(&format!(
                "diagnostics: {FILE} could not be read, {error}, so the launch changes nothing"
            ));
            return;
        }
    };
    log::line(&experiment.describe());
    if let Some(size) = experiment.tile_pool_mb {
        match pools::set_tile_pool_mb(size) {
            Ok(()) => log::line(&format!(
                "experiment: the game's tile_pool_mb setting is {size}, so it makes its tile pool at that size"
            )),
            Err(error) => log::line(&format!(
                "experiment: {error}, so the tile pool keeps the game's own size"
            )),
        }
    }
    if experiment.gpu_decompression_off {
        let configuration = DStorageConfiguration1 {
            disable_gpu_decompression: 1,
            ..DStorageConfiguration1::default()
        };
        let result = core.configure(&configuration);
        log::line(&format!(
            "experiment: DirectStorage told to leave GPU decompression off, and it answered {result:#010X}"
        ));
    }
}
