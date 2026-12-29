//! Keeps the game's finished shaders from one start to the next. The game has
//! hundreds of them made ready before its menu. The graphics driver keeps
//! finished ones on its own, but it loses them, and then it makes every one
//! anew, which takes up to 39 seconds. Here they stand in a file of the mod's,
//! and the game gets them from there.

pub mod file;
pub mod names;
pub mod pause;
pub mod shaders;
pub mod tally;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use acevo_core::log::Feature;
use acevo_hook::patch::Image;
use acevo_hook::pipelines::{self, Answer, Asked, Pipeline, Policy};
use acevo_hook::process;

use crate::file::Kept;
use crate::shaders::{Shaders, megabytes};

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("kept-shaders");

/// How often the thread looks whether the file is to be written.
const LOOK: Duration = Duration::from_secs(2);

/// Used by the threads the game makes its shaders on, which wait for each
/// other here, since the driver takes one after the other out of a library
/// and is slower the more ask at once.
static SHADERS: Mutex<Shaders> = Mutex::new(Shaders::new());

/// Whether the thread below has them for itself right now. The game's threads
/// go without them meanwhile, since that thread runs last of all and they
/// would wait for as long as the processor is busy.
static CLOSED: AtomicBool = AtomicBool::new(false);

/// How many were kept since the file was written.
static NEW: AtomicUsize = AtomicUsize::new(0);

/// When the game last asked for one, in milliseconds since the mod's start.
static ASKED: AtomicU64 = AtomicU64::new(0);
static START: LazyLock<Instant> = LazyLock::new(Instant::now);

/// The thread that reads the file and writes it anew, until it is told to stop.
struct Keeper {
    stop: SyncSender<()>,
    _running: JoinHandle<()>,
}

static KEEPER: OnceLock<Keeper> = OnceLock::new();

/// Why the shaders are not kept.
#[derive(Debug, thiserror::Error)]
enum StartError {
    #[error("LOCALAPPDATA is not set")]
    NoFolder,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("no thread could be started for the finished shaders, {0}")]
    NoThread(#[from] io::Error),
    #[error(transparent)]
    Install(#[from] pipelines::InstallError),
}

/// Has the game get its finished shaders from the file, where the build is one
/// the mod holds the places of.
pub fn install() {
    match start() {
        Ok(()) => LOG.info("the game's finished shaders are kept in a file for the next start"),
        Err(error) => LOG.warning(&format!(
            "{error}, so a start takes up to half a minute longer whenever the graphics driver has lost its finished shaders"
        )),
    }
}

fn start() -> Result<(), StartError> {
    let folder = std::env::var_os("LOCALAPPDATA").ok_or(StartError::NoFolder)?;
    let folder = PathBuf::from(folder).join("ACEvoPerf");
    let stamp = Image::main()
        .and_then(Image::stamp)
        .ok_or(StartError::NoStamp)?;
    LazyLock::force(&START);
    pipelines::install(Policy { find, made })?;
    let (stop, stopped) = sync_channel(1);
    let running = thread::Builder::new()
        .name("acevo kept shaders".to_owned())
        .spawn(move || run(&folder, stamp, &stopped))?;
    // the install above succeeds only once
    KEEPER.get_or_init(|| Keeper {
        stop,
        _running: running,
    });
    Ok(())
}

/// Writes the session's totals, for the summary at the end of the log, and
/// has the thread begin no other writing, since the game is exiting.
pub fn write_summary() {
    if let Some(keeper) = KEEPER.get() {
        // a full channel holds the same word already
        let _told = keeper.stop.try_send(());
    }
    match SHADERS.try_lock() {
        Ok(shaders) => LOG.info(&shaders.tally().line()),
        Err(TryLockError::Poisoned(shaders)) => LOG.info(&shaders.into_inner().tally().line()),
        Err(TryLockError::WouldBlock) => {}
    }
}

fn shaders() -> MutexGuard<'static, Shaders> {
    SHADERS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The game asks for a shader, on a thread of its own.
fn find(asked: &Asked) -> Answer {
    ASKED.store(since_start(), Ordering::Relaxed);
    if CLOSED.load(Ordering::Acquire) {
        return Answer::Make { keep: false };
    }
    let (line, answer) = {
        let mut shaders = shaders();
        (shaders.open(asked), shaders.find(asked))
    };
    if let Some(line) = line {
        LOG.info(&line);
    }
    answer
}

/// The game had one made, on a thread of its own.
fn made(asked: &Asked, pipeline: &Pipeline, took: Duration, keep: bool) {
    ASKED.store(since_start(), Ordering::Relaxed);
    if !CLOSED.load(Ordering::Acquire) && shaders().made(asked, pipeline, took, keep) {
        NEW.fetch_add(1, Ordering::Relaxed);
    }
}

fn since_start() -> u64 {
    u64::try_from(START.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn run(folder: &Path, stamp: u32, stopped: &Receiver<()>) {
    let kept = read(folder, stamp);
    shaders().read(kept);
    process::give_way();
    let mut written = None;
    let mut warned = false;
    while stopped.recv_timeout(LOOK) == Err(RecvTimeoutError::Timeout) {
        let quiet = since_start().saturating_sub(ASKED.load(Ordering::Relaxed));
        let ago = written.as_ref().map(Instant::elapsed);
        let new = NEW.load(Ordering::Relaxed);
        if !pause::is_due(new, Duration::from_millis(quiet), ago) {
            continue;
        }
        written = Some(Instant::now());
        match write(folder, stamp) {
            Ok(line) => LOG.info(&line),
            Err(error) if !warned => {
                warned = true;
                LOG.warning(&format!(
                    "the file could not be written, {error}, so the next start has the new ones made again"
                ));
            }
            Err(_) => {}
        }
    }
}

/// What the file has for this build of the game, or nothing where it is to
/// start over.
fn read(folder: &Path, stamp: u32) -> Kept {
    let bytes = match file::read(folder) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Kept::default(),
        Err(error) => {
            LOG.warning(&format!(
                "the file could not be read, {error}, so it starts over"
            ));
            return Kept::default();
        }
    };
    file::unpack(stamp, &bytes).unwrap_or_else(|refusal| {
        LOG.info(&format!(
            "the file is not used, since {refusal}, so it starts over"
        ));
        Kept::default()
    })
}

/// Writes all there is, and answers what to say of it.
fn write(folder: &Path, stamp: u32) -> io::Result<String> {
    CLOSED.store(true, Ordering::Release);
    let (kept, tally) = {
        let shaders = shaders();
        NEW.store(0, Ordering::Relaxed);
        (shaders.all(), shaders.tally().line())
    };
    CLOSED.store(false, Ordering::Release);
    let kept = kept.ok_or_else(|| io::Error::other("Direct3D did not hand them out"))?;
    let bytes = file::pack(stamp, &kept);
    file::write(folder, &bytes)?;
    Ok(format!(
        "{tally}, and the file has {} now, {}",
        kept.names.count(),
        megabytes(bytes.len())
    ))
}
