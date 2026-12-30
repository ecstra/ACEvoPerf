//! Starts a development build's session: its folder under
//! `%LOCALAPPDATA%\ACEvoPerf\sessions`, a copy of the mod's log there, and
//! the exception log and the samplers writing into it. It only makes
//! folders and starts threads inside the game, so a launch proves it, not a
//! unit test.

use std::path::PathBuf;

use base::log;
use engine::clock;

use crate::record::{LOG, exception_log, gpu_timing, sampler, session, system_memory_recorder};

/// Where a development build keeps its files.
#[derive(Debug, Default)]
pub struct Folders {
    /// Its home, where the experiment file lives, none where `LOCALAPPDATA`
    /// is not set.
    pub home: Option<PathBuf>,
    /// This launch's folder in it, none where it could not be made.
    pub session: Option<PathBuf>,
}

/// Starts the session and answers its folders.
pub fn start() -> Folders {
    let Some(home) = session::home(std::env::var_os("LOCALAPPDATA")) else {
        LOG.warning("LOCALAPPDATA is not set, so the development files go nowhere");
        return Folders::default();
    };
    let session = match session::create(&home, clock::local_date_time()) {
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
            system_memory_recorder::install(&folder);
            sampler::start(&folder);
            gpu_timing::start(&folder);
            Some(folder)
        }
        Err(error) => {
            LOG.warning(&format!(
                "could not make a session folder under {}, {error}, so the development files go nowhere",
                home.display()
            ));
            None
        }
    };
    Folders {
        home: Some(home),
        session,
    }
}
