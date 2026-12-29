//! Watches the ground's materials inside the game and logs what
//! `ground_textures` finds. It only hands the game's calls on to it, so a
//! launch of the game proves it, not a unit test.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, TryLockError};
use std::time::Instant;

use vram::gpu_crash_fix::hook::{self as texture_entries, InstallError, Policy};

use crate::hook::ground_materials::{self, Ground, GroundMaterial, Listener, Written};
use crate::record::LOG;
use crate::record::ground_textures::{GroundTextures, Material, News};

/// Told by the thread that starts the game's frames and by its loading
/// threads. None ever waits for another, and what one misses is counted.
static TEXTURES: LazyLock<Mutex<GroundTextures>> = LazyLock::new(Mutex::default);

/// Calls that found the lock taken.
static MISSED: AtomicU32 = AtomicU32::new(0);

/// The findings that get a line of their own. The summary counts them all.
const LINES: u32 = 60;

static LOGGED: AtomicU32 = AtomicU32::new(0);

/// The place of the ground's own values in the list, after its materials.
static OWN: AtomicUsize = AtomicUsize::new(usize::MAX);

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
        LOG.info(&format!(
            "the ground was drawn on with {} of the textures deleted while named, and the others went with their world",
            textures.confirmed()
        ));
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

/// The ground's own values go last in the list, so what is written over them
/// is found as well.
fn frame(ground: Ground) {
    let Ground { mut materials, own } = ground;
    OWN.store(materials.len(), Ordering::Relaxed);
    materials.push(own);
    let materials = materials.into_iter().map(material).collect();
    let news = textures().map(|mut textures| {
        let mut news = textures.frame(Instant::now(), materials);
        news.append(&mut textures.confirm());
        news
    });
    for news in news.into_iter().flatten() {
        tell(news);
    }
}

fn material(held: GroundMaterial) -> Material {
    Material {
        textures: held.textures,
        owner: held.owner,
        at: held.at,
        bytes: held.bytes,
    }
}

/// The next frame of the ground tells whether it is news.
fn given_back(number: u32) {
    if let Some(mut textures) = textures() {
        textures.given_back(Instant::now(), number);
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
            "the game deleted texture {number} and the ground is drawn on with it, as the {kind} of its material {material}"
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
        } => {
            let whose = if material == OWN.load(Ordering::Relaxed) {
                "the ground's own values".to_owned()
            } else {
                format!("the values of the ground's material {material}")
            };
            LOG.warning(&format!(
                "another material's {bytes} bytes are written at {at} on the card, over {whose}"
            ));
        }
    }
}
