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

use std::ffi::c_void;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use acevo_core::game_build;
use acevo_core::log::{self, Feature};
use acevo_hook::clock;
use acevo_hook::dstorage::{
    Core, DStorageCompressionFormat, DStorageConfiguration, DStorageConfiguration1, E_FAIL, GUID,
    HRESULT,
};
use acevo_hook::guard::guard;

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
    MOD.info(&format!(
        "ACEvoPerf {} loaded into {}",
        env!("CARGO_PKG_VERSION"),
        exe.file_name()
            .map_or_else(|| "the game".into(), |name| name.to_string_lossy())
    ));
    log_build(&exe);
    #[cfg(feature = "diag")]
    {
        acevo_diag::exception_log::start();
        acevo_diag::sampler::start(folder);
    }
    acevo_tile_wait::install();
    match Core::load(folder) {
        Ok(core) => {
            #[cfg(feature = "diag")]
            acevo_diag::experiment_apply::apply(folder, &core);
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

/// Opens `acevo_perf.log` in the game folder. Where the folder takes no new
/// file the mod forwards without a log, and a second open keeps the first
/// log, so neither error needs anything more.
fn open_log(folder: &Path) {
    match log::open(&folder.join("acevo_perf.log"), clock::local_time) {
        Ok(()) | Err(log::OpenError::AlreadyOpen | log::OpenError::Create(_)) => {}
    }
}

fn log_build(exe: &Path) {
    match game_build::read_exe_stamp(exe) {
        Ok(stamp) => match game_build::known_build(stamp) {
            Some(name) => MOD.info(&format!("game build {name}, exe stamp {stamp:#010X}")),
            None => MOD.warning(&format!(
                "unknown game build, exe stamp {stamp:#010X}, and the pass through works the same"
            )),
        },
        Err(error) => MOD.warning(&format!("could not read the game's build stamp, {error}")),
    }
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
