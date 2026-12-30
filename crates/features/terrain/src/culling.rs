//! Stops the game drawing ground nobody sees. The free roam world's ground
//! is made of tiles, and nothing on the processor's side of the game knows
//! how high they are. So it gives each a box of 1,000 m and more, draws tiles
//! that are nowhere near the view, and never hides one behind a hill. The mod
//! reads each tile's real heights from the game's own files, on a thread of
//! its own, and puts them in before the game takes the list. A list that is
//! still the one of the frame before is not taken again, which saves the
//! frame half a millisecond.

pub mod hook;
pub mod ledger;
pub mod places;

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SendError, SyncSender};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, JoinHandle};

use base::log::Feature;
use base::package::{Catalogue, PackageError};

use self::hook::GroundTiles;
use self::ledger::{Ledger, News, culling_box};
use crate::shared::files::Ground;
use crate::shared::tiles::Tile;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("terrain/culling");

/// How many tiles may wait to be measured, and how many measured ones to be
/// heard. The game's ground holds 512 at once.
const QUEUE: usize = 1024;

/// What the game's thread needs once a frame. It alone takes the lock, so
/// the lock is never waited on.
struct Watching {
    ledger: Ledger,
    ask: SyncSender<Tile>,
    news: Receiver<News>,
    /// The measuring thread, which ends when nobody can ask it any more.
    _measuring: JoinHandle<Result<(), SendError<News>>>,
}

static WATCHING: OnceLock<Mutex<Watching>> = OnceLock::new();

/// The tiles measured this session, for the log's summary.
static MEASURED: AtomicU64 = AtomicU64::new(0);

/// Watches the game place its ground, where the build is one the mod holds
/// the places of and its files can be read.
pub fn install(game_folder: &Path) {
    match start(game_folder) {
        Ok(()) => LOG.info(
            "the free roam ground gets its real heights from the game's files, so ground nobody sees is not drawn",
        ),
        Err(error) => LOG.warning(&format!(
            "{error}, so the game draws hidden ground as it always did"
        )),
    }
}

/// Why the ground is left as the game has it.
#[derive(Debug, thiserror::Error)]
enum StartError {
    #[error(transparent)]
    Package(#[from] PackageError),
    #[error(transparent)]
    Hook(#[from] hook::InstallError),
    #[error("the thread that measures the ground could not be started, {0}")]
    Thread(#[from] std::io::Error),
}

fn start(game_folder: &Path) -> Result<(), StartError> {
    let ground = Ground::open(game_folder)?;
    // until the watching below is set, the hook leaves every tile alone
    hook::install(on_tiles)?;
    let (ask, asked) = mpsc::sync_channel(QUEUE);
    let (tell, news) = mpsc::sync_channel(QUEUE);
    let measuring = thread::Builder::new()
        .name("acevo terrain culling".to_owned())
        .spawn(move || measure(ground, &asked, &tell))?;
    WATCHING.get_or_init(|| {
        Mutex::new(Watching {
            ledger: Ledger::default(),
            ask,
            news,
            _measuring: measuring,
        })
    });
    Ok(())
}

/// The game is about to take this frame's ground tiles.
fn on_tiles(tiles: &mut GroundTiles<'_>) {
    let Some(Ok(mut watching)) = WATCHING.get().map(Mutex::try_lock) else {
        return;
    };
    let Watching {
        ledger, ask, news, ..
    } = &mut *watching;
    for news in news.try_iter().take(QUEUE) {
        ledger.hear(news);
    }
    for tile in tiles.iter_mut() {
        let Some(place) = Tile::at(tile.x, tile.z, tile.level) else {
            continue;
        };
        if let Some(range) = ledger.range(place, |tile| ask.try_send(tile).is_ok()) {
            let (lowest, height) = culling_box(range);
            *tile.lowest = lowest;
            *tile.height = height;
        }
    }
}

/// Measures each tile asked about until nobody can ask any more, or until a
/// file turns out not to be what the mod knows.
fn measure(
    mut ground: Ground<Catalogue>,
    asked: &Receiver<Tile>,
    tell: &SyncSender<News>,
) -> Result<(), SendError<News>> {
    for tile in asked {
        match ground.measure(tile) {
            Ok(range) => {
                tell.send(News::Measured(tile, range))?;
                if MEASURED.fetch_add(1, Ordering::Relaxed) == 0 {
                    LOG.info(
                        "the free roam ground is here, and its tiles are measured as they appear",
                    );
                }
            }
            Err(error) => {
                LOG.warning(&format!(
                    "{error}, so the game draws hidden ground as it always did"
                ));
                return tell.send(News::Stopped);
            }
        }
    }
    Ok(())
}

/// Writes how much ground was measured and how often it was laid out, for the
/// summary at the end of the log.
pub fn write_summary() {
    LOG.info(&summary(
        MEASURED.load(Ordering::Relaxed),
        hook::packed_and_left(),
    ));
}

fn summary(measured: u64, (packed, left): (u64, u64)) -> String {
    if packed == 0 {
        return "no ground was laid out, which only free roam has".to_owned();
    }
    format!(
        "measured the heights of {measured} ground tiles, and laid the ground out {packed} times in {} frames",
        packed.saturating_add(left)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_line_tells_what_was_measured_and_laid_out() {
        assert_eq!(
            summary(0, (0, 0)),
            "no ground was laid out, which only free roam has"
        );
        assert_eq!(
            summary(812, (300, 17_700)),
            "measured the heights of 812 ground tiles, and laid the ground out 300 times in 18000 frames"
        );
    }
}
