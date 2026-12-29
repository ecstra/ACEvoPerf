//! The two finest levels of the ground, brought in by the mod in blocks near
//! the car, in place of the game's loads of whole squares. The game keeps
//! loading the coarser ones, and loads these too once the mod steps aside.

pub mod detail;
pub mod nearby;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SendError, SyncSender};
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use acevo_core::log::Feature;
use acevo_core::package::{Catalogue, PackageError};
use acevo_hook::ground_detail::{self, Fill, FrameEnd, Heights, Policy, Question, Queue};
use acevo_hook::{ground_loads, pool_remake};

use self::detail::PLACES;
use self::nearby::{Arrival, Card, LATE, Landing, Nearby, Note, Wanted};
use crate::shared::files::{Ground, HEADER, PACKAGE};
use crate::shared::tiles::Tile;

/// The name these lines carry in the mod's log.
const LOG: Feature = Feature::new("ground-detail");

/// The finest level the game loads of the heights itself, counted from the
/// coarsest of its five, which leaves the mod the two finest.
const FINEST_OF_THE_GAME: i32 = 2;

/// How many blocks may wait to go on the card, a megabyte of them.
const READ_AHEAD: usize = 16;

/// Whether the game is kept from loading the two finest levels.
static HOLDS: AtomicBool = AtomicBool::new(false);

/// All of it is worked on by the one thread the game builds its frames on,
/// so the lock is never waited on.
struct Working {
    nearby: Nearby<Heights>,
    /// Made with the first block, and gone once the ground is left.
    card: Option<ground_detail::Card>,
    /// The reading thread, which ends when nobody can ask it any more.
    _reading: JoinHandle<Result<(), SendError<Arrival>>>,
}

static WORKING: OnceLock<Mutex<Working>> = OnceLock::new();

/// Brings the finest ground in by block, where the build is one the mod
/// holds the places of and the game's package can be read.
pub fn install(game_folder: &Path) {
    match start(game_folder) {
        Ok(()) => LOG.info(
            "the finest detail of the free roam ground loads in parts, only around the car, so other textures get its room",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game loads its ground in whole squares"
        )),
    }
}

/// Why the ground is left as the game loads it.
#[derive(Debug, thiserror::Error)]
enum StartError {
    #[error(transparent)]
    Package(#[from] PackageError),
    #[error(transparent)]
    Loads(#[from] ground_loads::InstallError),
    #[error(transparent)]
    Detail(#[from] ground_detail::InstallError),
    #[error(transparent)]
    Pool(#[from] pool_remake::InstallError),
    #[error("the thread that reads the ground could not be started, {0}")]
    Thread(#[from] std::io::Error),
}

fn start(game_folder: &Path) -> Result<(), StartError> {
    let files = Catalogue::open(&game_folder.join(PACKAGE))?;
    let (to_read, wanted) = mpsc::sync_channel(PLACES);
    let (landing, arrived) = mpsc::sync_channel(READ_AHEAD);
    let reading = thread::Builder::new()
        .name("acevo-ground blocks".to_owned())
        .spawn(move || read(Ground::new(files, HEADER), &wanted, &landing))?;
    WORKING.get_or_init(|| {
        Mutex::new(Working {
            nearby: Nearby::new(PLACES, to_read, arrived),
            card: None,
            _reading: reading,
        })
    });
    pool_remake::watch()?;
    // the game may load everything until the mod answers for what it holds back
    ground_loads::hold_heights(finest)?;
    ground_detail::install(Policy {
        is_there,
        unknown,
        end_frame,
    })?;
    HOLDS.store(true, Ordering::Release);
    Ok(())
}

/// Reads each block asked for until nobody can ask any more.
fn read(
    mut ground: Ground<Catalogue>,
    wanted: &Receiver<Wanted>,
    landing: &SyncSender<Arrival>,
) -> Result<(), SendError<Arrival>> {
    for Wanted {
        place,
        square,
        block,
    } in wanted
    {
        let bytes = ground
            .block(square, block)
            .map_err(|error| error.to_string());
        landing.send(Arrival { place, bytes })?;
    }
    Ok(())
}

/// The finest level the game may load of a square's heights.
fn finest() -> Option<i32> {
    HOLDS.load(Ordering::Acquire).then_some(FINEST_OF_THE_GAME)
}

/// Whether the mod has the detail of a tile the game has not.
fn is_there(question: &Question<'_>) -> bool {
    let tile = Tile::new(question.level, question.x, question.z);
    working().zip(tile).is_some_and(|(mut working, tile)| {
        // before the answer, or the first frame after a new pool draws holes
        hear_of_the_pool(&mut working.nearby);
        working.nearby.ask(question.heights, tile, question.loaded)
    })
}

/// Has the ground come in again where the game made its texture pool anew,
/// which took every block off its texture.
fn hear_of_the_pool(nearby: &mut Nearby<Heights>) {
    if nearby.pool_made(pool_remake::times()) {
        LOG.info(
            "the game made its texture pool anew, so the ground around the car comes in once more",
        );
    }
}

fn unknown() {
    if let Some(mut working) = working() {
        working
            .nearby
            .step_aside("the game's ground is not laid out as the mod knows".to_owned());
    }
}

/// The game's lists of this frame are on their way to the card, so blocks
/// may come and go before the next one's.
fn end_frame(end: &FrameEnd) {
    let Some(mut working) = working() else {
        return;
    };
    let notes = {
        let Working { nearby, card, .. } = &mut *working;
        hear_of_the_pool(nearby);
        step(nearby, card, end)
    };
    for note in notes {
        match note {
            Note::Begins => {
                LOG.info("the first blocks of the ground around the car are on the graphics card");
            }
            Note::Crowded => LOG.warning(
                "more ground is near the car than the mod has room for, so some of it stays coarser",
            ),
            Note::Late(blocks) => LOG.warning(&format!(
                "{blocks} blocks of the ground near the car have been on their way for {} s, so some of it stays coarser",
                LATE.as_secs()
            )),
            Note::StepsAside(why) => LOG.warning(&format!(
                "{why}, so the game loads its ground in whole squares again"
            )),
        }
    }
    let is_done = working
        .card
        .as_ref()
        .is_none_or(ground_detail::Card::is_done);
    if working.nearby.stands_aside() && is_done {
        // nothing of the mod's can land in the game's own blocks any more
        HOLDS.store(false, Ordering::Release);
    }
    if working.nearby.is_empty() && is_done {
        working.card = None;
    }
}

/// Puts what was read on the card the game draws with, made here where
/// there is none yet.
fn step(
    nearby: &mut Nearby<Heights>,
    card: &mut Option<ground_detail::Card>,
    end: &FrameEnd,
) -> Vec<Note> {
    let now = Instant::now();
    let nothing = None::<&mut Drawing<'_>>;
    if nearby.is_empty() {
        return nearby.end_frame(now, nothing);
    }
    let Some(queue) = end.draws_with() else {
        return nearby.end_frame(now, nothing);
    };
    if card.as_ref().is_some_and(|card| !card.serves(&queue)) {
        // the renderer was made anew, and the old one's blocks are of no use
        nearby.forget();
        return nearby.end_frame(now, nothing);
    }
    let made = match card.take() {
        Some(card) => Ok(card),
        None => u32::try_from(PLACES)
            .map_err(|error| error.to_string())
            .and_then(|places| {
                ground_detail::Card::new(&queue, places).map_err(|error| error.to_string())
            }),
    };
    match made {
        Ok(made) => {
            let card = card.insert(made);
            nearby.end_frame(now, Some(&mut Drawing { card, queue }))
        }
        Err(why) => {
            nearby.step_aside(why);
            nearby.end_frame(now, nothing)
        }
    }
}

/// The card in the pause between two frames.
struct Drawing<'a> {
    card: &'a mut ground_detail::Card,
    queue: Queue<'a>,
}

impl Card<Heights> for Drawing<'_> {
    fn room(&mut self) -> usize {
        self.card.room()
    }

    fn land(&mut self, blocks: &[Landing<'_, Heights>]) -> Result<(), String> {
        let fills = blocks
            .iter()
            .map(|landing| {
                Ok(Fill {
                    heights: &landing.part.texture,
                    level: landing.part.block.level,
                    x: landing.part.block.x,
                    z: landing.part.block.z,
                    place: u32::try_from(landing.place)?,
                    bytes: landing.bytes,
                })
            })
            .collect::<Result<Vec<Fill<'_>>, std::num::TryFromIntError>>()
            .map_err(|error| error.to_string())?;
        self.card
            .fill(&self.queue, &fills)
            .map_err(|error| error.to_string())
    }
}

/// The lock, or nothing where another thread holds it, which none does
/// while the game runs.
fn working() -> Option<MutexGuard<'static, Working>> {
    match WORKING.get()?.try_lock() {
        Ok(working) => Some(working),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// Writes what came in, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(working) = working() {
        LOG.info(&working.nearby.summary());
    }
}
