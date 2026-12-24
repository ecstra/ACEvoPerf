//! Sizes the texture pool and the mesh budget to what the card has left
//! (BUG-002), at startup and at each graphics change.
//!
//! The game takes two fifths of what is left for each and never more than
//! 1,433 MB for textures, on any card. Here models keep what they need and
//! textures get the rest, less a part that stays free.
//!
//! At a graphics change the game also counts the memory in use while the old
//! renderer still waits to be freed, and sets memory aside for a world that
//! is already loaded, so it halved both pools for the rest of the session.
//! That count is corrected first. This crate frees nothing itself (BUG-006),
//! and the game's own sizing does the rest.

mod over;
pub mod rule;
mod shares;

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use acevo_core::header::System;
use acevo_core::log::Feature;
use acevo_hook::renderer_remake::{self, Policy};
use acevo_hook::{dxgi, system};

use crate::over::Over;
use crate::rule::Count;
use crate::shares::{Ask, LARGEST_TEXTURES_MB, Shares, Turn};

/// The name this crate's lines carry in the mod's log.
const LOG: Feature = Feature::new("pool-sizing");

/// The percent of the budget that stays free, and the one under Wine, where
/// the budget is the whole card and leaves nothing for other programs.
const KEPT: i64 = 5;
const KEPT_UNDER_WINE: i64 = 15;

/// What the sizings so far have shown, and which ask comes next. Only the
/// game's thread that remakes the renderer comes here, so the lock is never
/// waited on.
static SIZINGS: Mutex<(Count, Turn)> = Mutex::new((Count::new(), Turn::new()));

/// The percent that stays free on this system.
static KEPT_HERE: OnceLock<i64> = OnceLock::new();

/// The thread that looks at the memory in use. It ends once it has something
/// to tell or nothing to look at, or where the sender beside it goes.
static WATCHING: OnceLock<(SyncSender<()>, JoinHandle<()>)> = OnceLock::new();

/// Watches the game remake its renderer, where the build is one the mod
/// holds the places of.
pub fn install() {
    let kept = match system::system() {
        System::Wine { .. } => KEPT_UNDER_WINE,
        System::Windows { .. } | System::Unknown => KEPT,
    };
    KEPT_HERE.get_or_init(|| kept);
    match renderer_remake::install(Policy {
        renderer_comes: |remainder| {
            let (count, turn) = &mut *sizings();
            count.renderer_comes(remainder);
            turn.renderer_comes();
        },
        remainder,
    }) {
        Ok(()) => {
            LOG.info(&format!(
                "textures get what the card has left, with {kept} percent of it kept free, at startup and at each graphics change"
            ));
            watch_the_budget();
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so textures get no more than the game gives them, and a graphics change may shrink their pool"
        )),
    }
}

fn sizings() -> MutexGuard<'static, (Count, Turn)> {
    SIZINGS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The game asks what is left for its models, and then the same for its
/// textures.
fn remainder(own: i64) -> i64 {
    let (sizing, ask) = {
        let (count, turn) = &mut *sizings();
        let sizing = count.sized(own, renderer_remake::world_reserve_mb());
        (sizing, turn.next())
    };
    if let Some(change) = sizing.change {
        LOG.info(&rule::change_line(own, sizing.remainder, change));
    }
    let remainder = sizing.remainder;
    let Some(budget) = renderer_remake::budget_mb().filter(|_| remainder > 0) else {
        if ask == Ask::Textures {
            LOG.warning("the card's memory could not be read, so the game shares it out by itself");
        }
        return remainder;
    };
    let kept = KEPT_HERE.get().copied().unwrap_or(KEPT);
    let shares = Shares::of_the_card(remainder, budget, kept);
    match ask {
        Ask::Models => shares::answer(shares.models),
        Ask::Textures => {
            if !renderer_remake::raise_texture_limit_mb(LARGEST_TEXTURES_MB) {
                LOG.warning("the game's limit on its texture pool could not be raised");
            }
            LOG.info(&shares.line(budget, Shares::of_the_game(remainder)));
            shares::answer(shares.textures)
        }
    }
}

/// Starts the thread that says it once where the game stays over its budget.
fn watch_the_budget() {
    let (stop, stopped) = mpsc::sync_channel(0);
    let started = thread::Builder::new()
        .name("acevo-pool-sizing budget".to_owned())
        .spawn(move || watch(&stopped));
    match started {
        Ok(watching) => {
            WATCHING.get_or_init(|| (stop, watching));
        }
        Err(error) => LOG.warning(&format!(
            "{error}, so the log will not say where the game is over its video memory budget"
        )),
    }
}

/// Looks once a second at the card the game uses, the one it has the most
/// memory on.
fn watch(stopped: &Receiver<()>) {
    let Ok(adapters) = dxgi::adapters() else {
        return;
    };
    let mut over = Over::default();
    while stopped.recv_timeout(Duration::from_secs(1)) == Err(RecvTimeoutError::Timeout) {
        let cards = adapters.iter().filter(|adapter| !adapter.is_software());
        let Some(memory) = cards
            .filter_map(|card| card.local().ok())
            .max_by_key(|memory| memory.used)
        else {
            return;
        };
        if over.second(memory.used, memory.budget) {
            LOG.warning(&format!(
                "the game has used more video memory than Windows gives it for 10 s, {} of {} MB, so it may stutter. Another program may hold the rest",
                memory.used >> 20,
                memory.budget >> 20
            ));
            return;
        }
    }
}
