//! Watches the ground's materials inside the game and logs what
//! `ground_textures` finds. It only hands the game's calls on to it, so the
//! owner's launch proves it, not a unit test.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, TryLockError};
use std::time::Instant;

use acevo_hook::ground_materials::{self, GroundMaterial, Listener, Written};
use acevo_hook::texture_entries::{self, InstallError, Policy};

use crate::LOG;
use crate::ground_textures::{GroundTextures, Material, News};

/// Told by the thread that starts the game's frames and by its loading
/// threads. None ever waits for another, and what one misses is counted.
static TEXTURES: LazyLock<Mutex<GroundTextures>> = LazyLock::new(Mutex::default);

/// Calls that found the lock taken.
static MISSED: AtomicU32 = AtomicU32::new(0);

/// The findings that get a line of their own. The summary counts them all.
const LINES: u32 = 60;

static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Starts the watch. Where the feature that empties the entries is left out,
/// the numbers given back are heard all the same.
pub fn install() {
    texture_entries::watch(given_back);
    match texture_entries::install(Policy { given_back: |_| {} }) {
        Ok(()) | Err(InstallError::AlreadyInstalled) => {}
        Err(error) => {
            LOG.warning(&format!(
                "{error}, so no deleted texture is held against the ground's"
            ));
        }
    }
    match ground_materials::install(Listener { frame, written }) {
        Ok(()) => LOG.info("the ground's materials are held against the textures the game deletes"),
        Err(error) => LOG.warning(&format!(
            "{error}, so the ground's materials are not watched"
        )),
    }
}

/// Writes what was found, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(textures) = textures() {
        LOG.info(&textures.summary());
    }
    let missed = MISSED.load(Ordering::Relaxed);
    if missed > 0 {
        LOG.info(&format!(
            "the watch over the ground's materials missed {missed} calls, which came while it was at another"
        ));
    }
}

fn textures() -> Option<MutexGuard<'static, GroundTextures>> {
    match TEXTURES.try_lock() {
        Ok(textures) => Some(textures),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => {
            MISSED.fetch_add(1, Ordering::Relaxed);
            None
        }
    }
}

fn frame(materials: Vec<GroundMaterial>) {
    let materials = materials
        .into_iter()
        .map(|material| Material {
            textures: material.textures,
            owner: material.owner,
            at: material.at,
            bytes: material.bytes,
        })
        .collect();
    let news = textures().map(|mut textures| textures.frame(Instant::now(), materials));
    for news in news.into_iter().flatten() {
        tell(news);
    }
}

fn given_back(number: u32) {
    let news = textures().and_then(|mut textures| textures.given_back(Instant::now(), number));
    if let Some(news) = news {
        tell(news);
    }
}

fn written(written: &Written) {
    let news = textures()
        .and_then(|mut textures| textures.written(written.owner, written.at, written.bytes));
    if let Some(news) = news {
        tell(news);
    }
}

fn tell(news: News) {
    let line = LOGGED.fetch_add(1, Ordering::Relaxed);
    if line > LINES {
        return;
    }
    if line == LINES {
        LOG.warning("the ground's materials have more to tell, which only the summary counts");
        return;
    }
    match news {
        News::StillNamed {
            material,
            kind,
            number,
        } => LOG.warning(&format!(
            "the game deletes texture {number} while the ground's material {material} still names it for its {kind}"
        )),
        News::Changed {
            material,
            kind,
            old,
            new,
            given_back,
        } => {
            let given_back = given_back.map_or_else(
                || "never given back before".to_owned(),
                |ago| format!("last given back {:.1} s ago", ago.as_secs_f64()),
            );
            LOG.warning(&format!(
                "the ground's material {material} names texture {new} for its {kind} in place of {old}, a number {given_back}"
            ));
        }
        News::WrittenOver {
            material,
            at,
            bytes,
        } => LOG.warning(&format!(
            "another material's {bytes} bytes are written at {at} on the card, over the values of the ground's material {material}"
        )),
    }
}
