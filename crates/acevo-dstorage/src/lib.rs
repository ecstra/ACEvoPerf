//! The entry crate, built as the `dstorage.dll` the game imports. It only gets
//! the mod loaded and wires the other crates together, so moving to another
//! entry point means replacing this crate and nothing else.
//!
//! Each export hands its call to the game's own DirectStorage core and
//! answers with the core's result. The setup runs on the first call, never in
//! `DllMain`, which this DLL does not define.

#![expect(
    unsafe_code,
    reason = "the four exports the game calls, which hand its pointers to acevo-hook"
)]

mod unsupported;

use std::ffi::c_void;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use acevo_core::game_build;
use acevo_core::header::{self, Facts, GameBuild};
use acevo_core::log::{self, Feature};
use acevo_hook::dstorage::{
    Core, DStorageCompressionFormat, DStorageConfiguration, DStorageConfiguration1, E_FAIL, GUID,
    HRESULT,
};
use acevo_hook::guard::guard;
use acevo_hook::{clock, dxgi, exit_hook, system};

/// The name of the lines about the mod as a whole, its load and the game build.
const MOD: Feature = Feature::new("mod");

/// The name of the lines about the DirectStorage calls the mod hands on.
const DSTORAGE: Feature = Feature::new("dstorage");

/// The game's core, or `None` where it could not be loaded, set up once by
/// whichever export the game calls first.
static CORE: OnceLock<Option<Core>> = OnceLock::new();

static GET_FACTORY_LOGGED: AtomicBool = AtomicBool::new(false);
static SET_CONFIGURATION_LOGGED: AtomicBool = AtomicBool::new(false);
static SET_CONFIGURATION1_LOGGED: AtomicBool = AtomicBool::new(false);
static CREATE_CODEC_LOGGED: AtomicBool = AtomicBool::new(false);

fn core() -> Option<&'static Core> {
    CORE.get_or_init(|| guard(None, setup)).as_ref()
}

/// Opens the log, notes the game build and loads the game's core.
fn setup() -> Option<Core> {
    let exe = std::env::current_exe().ok()?;
    let folder = exe.parent()?;
    open_log(folder);
    if let Some(stamp) = write_header(&exe) {
        unsupported::tell(exe.clone(), stamp);
    }
    catch_exit();
    #[cfg(feature = "diag")]
    let diag = acevo_diag::session_start::start();
    #[cfg(feature = "diag")]
    let asked = acevo_diag::left_out::read(diag.home.as_deref());
    #[cfg(feature = "diag")]
    let left_out = |fix: &str| asked.has(fix);
    #[cfg(not(feature = "diag"))]
    let left_out = |_: &str| false;
    install_fixes(folder, &left_out);
    // it goes in front of a fix at the making of the renderer, so it comes behind it
    #[cfg(feature = "diag")]
    if let Some(views) = asked.views() {
        acevo_testbench::draw_views(views);
    }
    #[cfg(feature = "diag")]
    if !left_out("corner-shade") {
        acevo_testbench::keep_both_corner_shades(acevo_corner_shade::shader::SHADERS);
    }
    #[cfg(feature = "diag")]
    if asked.slow_start() {
        acevo_testbench::start_slowly();
    }
    #[cfg(feature = "diag")]
    install_recorders(&diag, &asked);
    #[cfg(feature = "diag")]
    let session = diag.session.clone();
    #[cfg(feature = "diag")]
    acevo_testbench::install(diag.session);
    // the time stamps go in front of calls the others look for, so they come last
    #[cfg(feature = "diag")]
    if let Some(session) = &session {
        acevo_diag::steps_recorder::install(session);
    }
    match Core::load(folder) {
        Ok(core) => {
            if !left_out("decompression") {
                acevo_decompression::install(&core);
            }
            #[cfg(feature = "diag")]
            if let Some(home) = &diag.home {
                acevo_diag::experiment_apply::apply(home, &core);
            }
            match core.sdk_version() {
                Some(version) => DSTORAGE.info(&format!(
                    "the game's own core, SDK version {version:#X}, every call handed to it unchanged"
                )),
                None => {
                    DSTORAGE.warning("the game's own core, which reports no SDK version");
                }
            }
            Some(core)
        }
        Err(error) => {
            DSTORAGE.error(&format!("{error}, so every DirectStorage call fails"));
            None
        }
    }
}

/// Puts every fix in place that needs no DirectStorage, all but the ones a
/// development build is told to leave out.
fn install_fixes(folder: &Path, left_out: &dyn Fn(&str) -> bool) {
    // the sooner it stands there, the fewer holes Windows' heap gets
    if !left_out("game-memory") {
        acevo_game_memory::install();
    }
    acevo_tile_wait::install();
    if !left_out("kept-shaders") {
        acevo_kept_shaders::install();
    }
    if !left_out("pool-sizing") {
        acevo_pool_sizing::install();
    }
    if !left_out("culling") {
        acevo_culling::install();
    }
    if !left_out("corner-shade") {
        acevo_corner_shade::install();
    }
    if !left_out("ground") {
        acevo_ground::install(folder);
    }
    if !left_out("ground-detail") {
        acevo_ground::in_parts::install(folder);
    }
    if !left_out("ground-room") {
        acevo_ground_room::install();
    }
    if !left_out("texture-entries") {
        acevo_texture_entries::install();
    }
    if !left_out("texture-order") {
        acevo_texture_order::install();
    }
    if !left_out("texture-loads") {
        acevo_texture_loads::install();
    }
    if !left_out("model-pieces") {
        acevo_model_pieces::install();
        if !left_out("skeletons") {
            acevo_model_pieces::install_skeletons();
        }
    }
    if !left_out("car-pictures") {
        acevo_car_pictures::install();
    }
    if !left_out("own-moment") {
        acevo_own_moment::install();
    }
    if !left_out("traffic-ground") {
        acevo_traffic_ground::install();
    }
    if !left_out("old-ground") {
        acevo_old_ground::install();
    }
    if !left_out("old-memory") {
        acevo_old_memory::install();
    }
    if !left_out("old-shapes") {
        acevo_old_shapes::install();
    }
    if !left_out("tile-parts") {
        acevo_tile_parts::install();
    }
    if !left_out("visible-triangles") {
        acevo_visible_triangles::install();
    }
    if !left_out("shared-corners") {
        acevo_shared_corners::install();
    }
    if !left_out("draw-threads") {
        acevo_draw_threads::install();
    }
    if !left_out("physics-rest") {
        acevo_physics_rest::install();
    }
    if !left_out("far-mirrors") {
        acevo_far_mirrors::install();
    }
    if !left_out("smooth-resume") {
        acevo_smooth_resume::install();
    }
    if !left_out("maker-logos") {
        acevo_maker_logos::install();
    }
    if !left_out("load-threads") {
        acevo_load_threads::install();
    }
    if !left_out("ready-ground") {
        acevo_ready_ground::install();
    }
}

/// Starts what only a development build writes down, after every fix is in.
#[cfg(feature = "diag")]
fn install_recorders(
    diag: &acevo_diag::session_start::Folders,
    asked: &acevo_diag::left_out::LeftOut,
) {
    acevo_diag::ground_watch::install();
    if asked.records("passes") {
        acevo_diag::passes::install();
    }
    if let Some(session) = &diag.session {
        if asked.records("places") {
            acevo_diag::places_recorder::install(session);
        }
        if asked.records(acevo_diag::load_looks_recorder::NAME) {
            acevo_diag::load_looks_recorder::install(session);
        }
        acevo_diag::car_steps_recorder::install(session);
        acevo_diag::stalls_recorder::install(diag.home.as_deref(), session);
        acevo_diag::placings_recorder::install(session);
    }
}

/// Opens `acevo_perf.log` in the game folder. Where the folder takes no new
/// file the mod forwards without a log, and a second open keeps the first
/// log, so neither error needs anything more.
fn open_log(folder: &Path) {
    match log::open(&folder.join("acevo_perf.log"), clock::local_time) {
        Ok(()) | Err(log::OpenError::AlreadyOpen | log::OpenError::Create(_)) => {}
    }
}

/// Opens the log with what ran and on what: the mod, the game build, the
/// system and each GPU, before any feature writes its own line. Answers the
/// exe stamp where it is one the mod does not know.
fn write_header(exe: &Path) -> Option<u32> {
    let game = match game_build::read_exe_stamp(exe) {
        Ok(stamp) => match game_build::known_build(stamp) {
            Some(name) => GameBuild::Known { name, stamp },
            None => GameBuild::Unknown { stamp },
        },
        Err(error) => GameBuild::Unread {
            error: error.to_string(),
        },
    };
    let unknown = match game {
        GameBuild::Unknown { stamp } => Some(stamp),
        GameBuild::Known { .. } | GameBuild::Unread { .. } => None,
    };
    let (gpus, unlisted) = match dxgi::gpus() {
        Ok(gpus) => (gpus, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    let facts = Facts {
        version: env!("CARGO_PKG_VERSION"),
        commit: env!("ACEVO_COMMIT"),
        game,
        system: system::system(),
        gpus,
    };
    for (level, line) in header::lines(&facts) {
        MOD.write(level, &line);
    }
    if let Some(error) = unlisted {
        MOD.warning(&format!("{error}, so no GPU is named"));
    }
    unknown
}

/// Catches the game's exit calls, which end the process with no window
/// closing first, so the log can end with its summary.
fn catch_exit() {
    match exit_hook::install(write_summary) {
        Ok(caught) => MOD.info(&format!(
            "the summary is written when the game calls {}",
            caught.join(" or ")
        )),
        Err(error) => MOD.warning(&format!("{error}, so the log ends with no summary")),
    }
}

/// What each part did this session, written once as the game exits.
fn write_summary() {
    MOD.info("the game is exiting, so here is what each part did this session");
    acevo_game_memory::write_summary();
    acevo_tile_wait::write_summary();
    acevo_ground::write_summary();
    acevo_ground::in_parts::write_summary();
    acevo_ground_room::write_summary();
    acevo_texture_entries::write_summary();
    acevo_texture_order::write_summary();
    acevo_texture_loads::write_summary();
    acevo_model_pieces::write_summary();
    acevo_car_pictures::write_summary();
    acevo_own_moment::write_summary();
    acevo_traffic_ground::write_summary();
    acevo_old_ground::write_summary();
    acevo_old_memory::write_summary();
    acevo_old_shapes::write_summary();
    acevo_tile_parts::write_summary();
    acevo_visible_triangles::write_summary();
    acevo_shared_corners::write_summary();
    acevo_draw_threads::write_summary();
    acevo_physics_rest::write_summary();
    acevo_far_mirrors::write_summary();
    acevo_kept_shaders::write_summary();
    acevo_smooth_resume::write_summary();
    acevo_maker_logos::write_summary();
    acevo_ready_ground::write_summary();
    #[cfg(feature = "diag")]
    acevo_diag::steps_recorder::write_summary();
    #[cfg(feature = "diag")]
    acevo_diag::ground_watch::write_summary();
    #[cfg(feature = "diag")]
    acevo_diag::passes::write_summary();
    #[cfg(feature = "diag")]
    acevo_diag::places_recorder::write_summary();
    #[cfg(feature = "diag")]
    acevo_diag::car_steps_recorder::write_summary();
    #[cfg(feature = "diag")]
    acevo_diag::stalls_recorder::write_summary();
    #[cfg(feature = "diag")]
    acevo_diag::placings_recorder::write_summary();
    #[cfg(feature = "diag")]
    acevo_diag::gpu_timing::write_summary();
}

/// Logs an export's first call and its result, once per export.
fn log_first_call(logged: &AtomicBool, export: &str, result: HRESULT) {
    if !logged.swap(true, Ordering::Relaxed) {
        guard((), || {
            DSTORAGE.info(&format!(
                "{export} first called, the core answered {result:#010X}"
            ));
        });
    }
}

/// `DStorageGetFactory`, handed to the game's own core.
///
/// # Safety
///
/// The game passes `riid` and `ppv` as DirectStorage documents them.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DStorageGetFactory(
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let Some(core) = core() else {
        return E_FAIL;
    };
    // SAFETY: the game's own arguments, handed on as they came.
    let result = unsafe { core.get_factory(riid, ppv) };
    log_first_call(&GET_FACTORY_LOGGED, "DStorageGetFactory", result);
    #[cfg(feature = "diag")]
    if result >= 0 && acevo_diag::gpu_timing::running() {
        guard((), || {
            // SAFETY: the core answered with success, so ppv holds the factory it made for the game.
            let watched = unsafe { acevo_hook::gpu_timer::watch_factory(ppv) };
            acevo_diag::gpu_timing::factory_watched(watched);
        });
    }
    result
}

/// `DStorageSetConfiguration`, widened and handed to the game's own core.
///
/// # Safety
///
/// The game passes `configuration` as DirectStorage documents it.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DStorageSetConfiguration(
    configuration: *const DStorageConfiguration,
) -> HRESULT {
    let Some(core) = core() else {
        return E_FAIL;
    };
    // SAFETY: the game's own argument, handed on as it came.
    let result = unsafe { core.set_configuration(configuration) };
    log_first_call(
        &SET_CONFIGURATION_LOGGED,
        "DStorageSetConfiguration",
        result,
    );
    result
}

/// `DStorageSetConfiguration1`, handed to the game's own core.
///
/// # Safety
///
/// The game passes `configuration` as DirectStorage documents it.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DStorageSetConfiguration1(
    configuration: *const DStorageConfiguration1,
) -> HRESULT {
    let Some(core) = core() else {
        return E_FAIL;
    };
    // SAFETY: the game's own argument, handed on as it came.
    let result = unsafe { core.set_configuration1(configuration) };
    log_first_call(
        &SET_CONFIGURATION1_LOGGED,
        "DStorageSetConfiguration1",
        result,
    );
    result
}

/// `DStorageCreateCompressionCodec`, handed to the game's own core.
///
/// # Safety
///
/// The game passes `riid` and `ppv` as DirectStorage documents them.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DStorageCreateCompressionCodec(
    format: DStorageCompressionFormat,
    num_threads: u32,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let Some(core) = core() else {
        return E_FAIL;
    };
    // SAFETY: the game's own arguments, handed on as they came.
    let result = unsafe { core.create_compression_codec(format, num_threads, riid, ppv) };
    log_first_call(
        &CREATE_CODEC_LOGGED,
        "DStorageCreateCompressionCodec",
        result,
    );
    result
}
