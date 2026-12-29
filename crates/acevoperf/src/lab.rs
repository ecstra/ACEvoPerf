//! What only a test build has, the recorders and the test keys, put in place
//! around the fixes. A player's build has none of it.

use std::ffi::c_void;

use acevo_diag::asked::{self, Asked};
use acevo_diag::session_start::{self, Folders};
use acevo_diag::{
    car_steps_recorder, experiment_apply, gpu_timing, ground_watch, load_looks_recorder, passes,
    places_recorder, placings_recorder, stalls_recorder, steps_recorder,
};
use acevo_hook::dstorage::Core;
use acevo_hook::guard::guard;

use crate::settings::Settings;

/// Where a launch writes and what it asks for.
pub(crate) struct Lab {
    folders: Folders,
    asked: Asked,
}

impl Lab {
    /// Before any fix starts.
    pub(crate) fn open() -> Lab {
        let folders = session_start::start();
        let asked = asked::read(folders.home.as_deref());
        Lab { folders, asked }
    }

    /// Behind all fixes, since several of these go in front of one.
    pub(crate) fn start(&self, settings: &Settings) {
        // it goes in front of a fix at the making of the renderer
        if let Some(views) = self.asked.views() {
            acevo_testbench::draw_views(views);
        }
        if settings.is_on("corner-shade") {
            acevo_testbench::keep_both_corner_shades(drawing::corner_shade::shader::SHADERS);
        }
        if self.asked.slow_start() {
            acevo_testbench::start_slowly();
        }
        ground_watch::install();
        if self.asked.records("passes") {
            passes::install();
        }
        if let Some(session) = &self.folders.session {
            if self.asked.records("places") {
                places_recorder::install(session);
            }
            if self.asked.records(load_looks_recorder::NAME) {
                load_looks_recorder::install(session);
            }
            car_steps_recorder::install(session);
            stalls_recorder::install(self.folders.home.as_deref(), session);
            placings_recorder::install(session);
        }
        acevo_testbench::install(self.folders.session.clone());
        // the time stamps go in front of calls the others look for
        if let Some(session) = &self.folders.session {
            steps_recorder::install(session);
        }
    }

    /// Before the game asks its DirectStorage for anything.
    pub(crate) fn start_at_the_core(&self, core: &Core) {
        if let Some(home) = &self.folders.home {
            experiment_apply::apply(home, core);
        }
    }
}

/// The game has its factory, whose queues tell which graphics device it uses.
///
/// # Safety
///
/// The core has just put the factory at `made`.
pub(crate) unsafe fn factory_made(made: *mut *mut c_void) {
    if gpu_timing::running() {
        guard((), || {
            // SAFETY: the factory stands there, as the caller's contract says.
            let watched = unsafe { acevo_hook::gpu_timer::watch_factory(made) };
            gpu_timing::factory_watched(watched);
        });
    }
}

pub(crate) fn write_summaries() {
    steps_recorder::write_summary();
    ground_watch::write_summary();
    passes::write_summary();
    places_recorder::write_summary();
    car_steps_recorder::write_summary();
    stalls_recorder::write_summary();
    placings_recorder::write_summary();
    gpu_timing::write_summary();
}
