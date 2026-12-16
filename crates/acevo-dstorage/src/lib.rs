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
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use acevo_core::game_build;
use acevo_core::header::{self, Facts, GameBuild};
use acevo_core::log::{self, Feature};
use acevo_core::session::WindowWatch;
use acevo_hook::dstorage::{
    Core, DStorageCompressionFormat, DStorageConfiguration, DStorageConfiguration1, E_FAIL, GUID,
    HRESULT,
};
use acevo_hook::guard::guard;
use acevo_hook::{clock, dxgi, system, window};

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
    write_header(&exe);
    watch_for_close();
    #[cfg(feature = "diag")]
    let diag_home = acevo_diag::session_start::start();
    acevo_tile_wait::install();
    match Core::load(folder) {
        Ok(core) => {
            #[cfg(feature = "diag")]
            if let Some(home) = &diag_home {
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

/// Opens `acevo_perf.log` in the game folder. Where the folder takes no new
/// file the mod forwards without a log, and a second open keeps the first
/// log, so neither error needs anything more.
fn open_log(folder: &Path) {
    match log::open(&folder.join("acevo_perf.log"), clock::local_time) {
        Ok(()) | Err(log::OpenError::AlreadyOpen | log::OpenError::Create(_)) => {}
    }
}

/// Opens the log with what ran and on what: the mod, the game build, the
/// system and each GPU, before any feature writes its own line.
fn write_header(exe: &Path) {
    let game = match game_build::read_exe_stamp(exe) {
        Ok(stamp) => match game_build::known_build(stamp) {
            Some(name) => GameBuild::Known { name, stamp },
            None => GameBuild::Unknown { stamp },
        },
        Err(error) => GameBuild::Unread {
            error: error.to_string(),
        },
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
}

/// The game's main thread, whose window going away means the game quits.
const GAME_THREAD: &str = "GameThread";

/// How often the watch looks for the window, often enough to see it go
/// before the process ends.
const WATCH_PERIOD: Duration = Duration::from_millis(250);

/// The running watch. Its owner keeps the sender, so the thread runs until
/// the process ends, and a send or a drop of the sender stops it.
struct Closing {
    _stop: SyncSender<()>,
    _thread: JoinHandle<()>,
}

static CLOSING: OnceLock<Closing> = OnceLock::new();

/// Starts the thread that writes the summary when the game's window goes.
fn watch_for_close() {
    let (stop, stopped) = mpsc::sync_channel(1);
    let spawned = thread::Builder::new()
        .name("acevo summary".to_owned())
        .spawn(move || watch(&stopped));
    match spawned {
        Ok(thread) => {
            let running = Closing {
                _stop: stop,
                _thread: thread,
            };
            // A second start drops its own sender here, which stops its thread at once.
            if CLOSING.set(running).is_err() {
                MOD.warning("the summary's watch was already running");
            }
        }
        Err(error) => MOD.warning(&format!(
            "could not start the summary's watch, {error}, so the log ends with no summary"
        )),
    }
}

fn watch(stopped: &Receiver<()>) {
    let mut window = WindowWatch::default();
    loop {
        match stopped.recv_timeout(WATCH_PERIOD) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
        let present = window::thread_window_hung(GAME_THREAD).is_some();
        if window.went_away(present) {
            guard((), write_summary);
        }
    }
}

/// What each part did this session. A window the game makes again writes
/// another, and the last one in the log is the session's.
fn write_summary() {
    MOD.info("the game's window closed, so here is what each part did this session");
    acevo_tile_wait::write_summary();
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
