//! Has a server's traffic drive evenly. A server moves its cars by one beat
//! and sends them by another, so a packet has a car further on than the time
//! since the last one, or less far. The game took that time for the car's own,
//! and each car crawled for some packets and lurched at the next. Here each
//! packet stands for the time its car really drove, by its way and its speed.

pub mod cars;
pub mod hook;
pub mod path;
pub mod places;

use std::sync::{LazyLock, Mutex, MutexGuard, TryLockError};

use base::log::Feature;

use self::cars::Cars;
use self::hook::Policy;

/// The name this fix's lines carry in the mod's log.
const LOG: Feature = Feature::new("physics/traffic-smoothing");

/// Used by the physics' own thread, and read once as the game exits.
static CARS: LazyLock<Mutex<Cars>> = LazyLock::new(Mutex::default);

/// Has the traffic of a server go on evenly, where the build is one the mod
/// holds the places of.
pub fn install() {
    let policy = Policy {
        look: || {
            if let Some(mut cars) = cars() {
                cars.look();
            }
        },
        place: |number, packet, now| cars()?.place(number, packet, now),
    };
    match hook::install(policy) {
        Ok(()) => LOG.info("traffic on a server goes on evenly from one packet to the next"),
        Err(error) => LOG.warning(&format!("{error}, so traffic jerks on a server")),
    }
}

/// Writes the session's totals, for the summary at the end of the log.
pub fn write_summary() {
    if let Some(cars) = cars() {
        LOG.info(&cars.summary());
    }
}

/// The lock, or nothing where another thread holds it right now.
fn cars() -> Option<MutexGuard<'static, Cars>> {
    match CARS.try_lock() {
        Ok(cars) => Some(cars),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}
