//! The mod, `acevoperf.dll`. It has the four functions of DirectStorage's
//! `dstorage.dll`, so whoever loads it in that one's place, as the `loader`
//! does, needs to know nothing else of it. Each call goes on to the game's own
//! DirectStorage core and is answered with the core's result.
//!
//! The first call starts the mod, never `DllMain`, which this DLL does not
//! define. A start that goes wrong leaves the calls going to the core.

#![expect(
    unsafe_code,
    reason = "the four exports the game calls, which hand its pointers to acevo-hook"
)]

mod fixes;
#[cfg(feature = "diag")]
mod lab;
mod notice;
mod settings;
mod unsupported;

use std::ffi::c_void;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use acevo_core::game_build::{self, Version};
use acevo_core::header::{self, Facts, GameBuild};
use acevo_core::log::{self, Feature};
use acevo_hook::dstorage::{
    Core, DStorageCompressionFormat, DStorageConfiguration, DStorageConfiguration1, E_FAIL, GUID,
    HRESULT,
};
use acevo_hook::guard::guard;
use acevo_hook::{clock, dxgi, exit_hook, system};

use crate::fixes::Folders;
use crate::settings::Settings;

/// The mod's own folder in the game's, which its DLL stands in too.
const FOLDER: &str = "acevoperf";

/// The name of the lines about the mod as a whole, its load and the game build.
const MOD: Feature = Feature::new("mod");

/// The name of the lines about the DirectStorage calls the mod hands on.
const DSTORAGE: Feature = Feature::new("dstorage");

/// The game's core, or `None` where it could not be loaded, set up once by
/// whichever export the game calls first.
static CORE: OnceLock<Option<Core>> = OnceLock::new();

/// What the player has switched off, for the summary as the game exits.
static SETTINGS: OnceLock<Settings> = OnceLock::new();

static GET_FACTORY_LOGGED: AtomicBool = AtomicBool::new(false);
static SET_CONFIGURATION_LOGGED: AtomicBool = AtomicBool::new(false);
static SET_CONFIGURATION1_LOGGED: AtomicBool = AtomicBool::new(false);
static CREATE_CODEC_LOGGED: AtomicBool = AtomicBool::new(false);

fn core() -> Option<&'static Core> {
    guard(None, || CORE.get_or_init(set_up).as_ref())
}

/// Starts the mod around the game's core and answers the core.
fn set_up() -> Option<Core> {
    let exe = std::env::current_exe().ok()?;
    let game = exe.parent()?.to_path_buf();
    let own = game.join(FOLDER);
    let folders = Folders { game, own };
    let started = guard(None, || Some(start(&exe, &folders)));
    let core = load_core(&folders.game)?;
    if let Some(started) = started {
        guard((), || started.go_on(&core));
    }
    Some(core)
}

/// What the first half of the start leaves for the second.
struct Started {
    settings: &'static Settings,
    #[cfg(feature = "diag")]
    lab: lab::Lab,
}

/// Opens the log, reads the settings and starts all that needs no
/// DirectStorage.
fn start(exe: &Path, folders: &Folders) -> Started {
    open_log(&folders.own);
    let unknown = write_header(exe);
    if let Some(stamp) = unknown {
        unsupported::tell(exe.to_path_buf(), stamp, &folders.own);
    }
    let settings = SETTINGS.get_or_init(|| read_settings(&folders.own, unknown.is_none()));
    catch_exit();
    #[cfg(feature = "diag")]
    let lab = lab::Lab::open();
    fixes::start(settings, folders);
    #[cfg(feature = "diag")]
    lab.start(settings);
    Started {
        settings,
        #[cfg(feature = "diag")]
        lab,
    }
}

impl Started {
    /// Starts what sets up the game's DirectStorage, before the game asks it
    /// for anything.
    fn go_on(&self, core: &Core) {
        fixes::start_at_the_core(self.settings, core);
        #[cfg(feature = "diag")]
        self.lab.start_at_the_core();
    }
}

fn load_core(game: &Path) -> Option<Core> {
    match Core::load(game) {
        Ok(core) => {
            match core.sdk_version() {
                Some(version) => DSTORAGE.info(&format!(
                    "every call goes on to the game's own core, SDK version {version:#X}"
                )),
                None => DSTORAGE.warning(
                    "every call goes on to the game's own core, which reports no SDK version",
                ),
            }
            Some(core)
        }
        Err(error) => {
            DSTORAGE.error(&format!("{error}, so every DirectStorage call fails"));
            None
        }
    }
}

/// Opens `acevoperf.log`. Where the folder takes no new file the mod runs
/// without a log, and a second open keeps the first log, so neither error
/// needs anything more.
fn open_log(own: &Path) {
    match log::open(&own.join("acevoperf.log"), clock::local_time) {
        Ok(()) | Err(log::OpenError::AlreadyOpen | log::OpenError::Create(_)) => {}
    }
}

/// What the player has switched off. Where the file has a mistake the game
/// waits until the player has read of it, so nobody drives with a fix on that
/// they meant to be off. On a game version the mod does not know it is off
/// anyway, and says so in a box of its own.
fn read_settings(own: &Path, is_known: bool) -> Settings {
    let loaded = settings::load(own);
    for (level, line) in &loaded.log {
        MOD.write(*level, line);
    }
    if let Some(text) = loaded.tell.filter(|_| is_known) {
        notice::wait(text);
    }
    loaded.settings
}

/// Opens the log with what ran and on what: the mod, the game build, the
/// system and each GPU, before any feature writes its own line. Answers the
/// exe stamp where it is one the mod does not know.
fn write_header(exe: &Path) -> Option<u32> {
    let game = match game_build::read_exe_stamp(exe) {
        Ok(stamp) => match Version::of(stamp) {
            Some(version) => GameBuild::Known {
                name: version.name(),
                stamp,
            },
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
    if let Some(settings) = SETTINGS.get() {
        fixes::write_summaries(settings);
    }
    #[cfg(feature = "diag")]
    lab::write_summaries();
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
    if result >= 0 {
        // SAFETY: the core answered with success, so ppv holds the factory it made for the game.
        unsafe { lab::factory_made(ppv) };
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
