//! Starts a development build's session: its folder under
//! `%LOCALAPPDATA%\ACEvoPerf\sessions`, a copy of the mod's log there, and
//! the exception log and the samplers writing into it. It only makes
//! folders and starts threads inside the game, so a launch of the game proves
//! it, not a unit test.

use std::path::PathBuf;

use acevo_core::log;
use acevo_hook::clock;

use crate::{LOG, exception_log, gpu_timing, sampler, session};

/// Starts the session and answers the development build's home, where the
/// experiment file lives, none where `LOCALAPPDATA` is not set.
pub fn start() -> Option<PathBuf> {
    let Some(home) = session::home(std::env::var_os("LOCALAPPDATA")) else {
        LOG.warning("LOCALAPPDATA is not set, so the development files go nowhere");
        return None;
    };
    match session::create(&home, clock::local_date_time()) {
        Ok(folder) => {
            if let Err(error) = log::copy_to(&folder.join("acevo_perf.log")) {
                LOG.warning(&format!(
                    "could not copy the log into the session folder, {error}"
                ));
            }
            LOG.info(&format!(
                "this launch's development files go to {}",
                folder.display()
            ));
            exception_log::start(&folder);
            sampler::start(&folder);
            gpu_timing::start(&folder);
        }
        Err(error) => LOG.warning(&format!(
            "could not make a session folder under {}, {error}, so the development files go nowhere",
            home.display()
        )),
    }
    Some(home)
}
