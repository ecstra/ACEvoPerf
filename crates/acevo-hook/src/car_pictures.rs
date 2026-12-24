//! The game's store of car pictures, at each known build's own spots. The car
//! selection fills it with one picture for each car model, and the game
//! empties it before a race and not before free roam (BUG-022). Here a
//! feature has the game empty it as any world begins to load. The game's own
//! emptying runs in the same loop on the same thread, right before the loads.

mod store;

use std::sync::OnceLock;

use acevo_sys::game;

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// The game's first call in the load of a world, with the platform object,
/// the world there is and what is to be loaded. It may throw, and an
/// exception of its own passes through the mod's frame to the game's handler.
type Load = unsafe extern "system-unwind" fn(platform: usize, world: usize, asked: usize);

/// The game's own emptying of the store, which looks at nothing of the
/// command it is handed. It may throw as the call above.
type Empty = unsafe extern "system-unwind" fn(client: usize, command: usize);

/// What a feature hears, on the game's own thread, so it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The game emptied a store that had some pictures.
    pub emptied: fn(Emptied),
}

/// One emptying of the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emptied {
    /// The pictures it had before.
    pub before: u64,
    /// The ones it still has.
    pub left: u64,
}

struct Installed {
    load: Load,
    empty: Empty,
    /// The table of the menu's object, which tells it from another.
    table: usize,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why the store is left as the game has it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} keeps its car pictures")]
    NotOnThisBuild(&'static str),
    #[error("the car pictures are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has the game empty the store as
/// each world begins to load.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let places = build
        .car_pictures
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let spot = &places.load;
    image.check(&[
        (spot.run, spot.bytes),
        (places.empty, &places.empty_bytes),
        (places.code, &places.code_bytes),
        (places.parts, &places.parts_bytes),
        (places.menu, &places.menu_bytes),
        (places.entry, &places.entry_bytes),
        (places.interface, &places.interface_bytes),
        (places.count, &places.count_bytes),
    ])?;
    let address = |rva: usize| image.address(rva).ok_or(PatchError::OutOfReach);
    let (load, empty) = (address(spot.thunk)?, address(places.empty)?);
    let installed = Installed {
        // SAFETY: the thunk goes to the first call of a world's load, and the bytes checked before it show its arguments.
        load: unsafe { std::mem::transmute::<usize, Load>(load) },
        // SAFETY: the thunk goes to the game's handler that empties the store, whose bytes checked above take the client alone.
        empty: unsafe { std::mem::transmute::<usize, Empty>(empty) },
        table: address(places.table)?,
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    let ours: Load = on_load;
    cave.fill(&code::jump(ours as usize))?;
    let call = spot
        .run
        .checked_add(spot.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, spot.thunk, cave.address())?;
    Ok(())
}

unsafe extern "system-unwind" fn on_load(platform: usize, world: usize, asked: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    installed.empty_store(platform);
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.load)(platform, world, asked) };
}

impl Installed {
    /// Has the game empty the store where it has any picture.
    fn empty_store(&self, platform: usize) {
        let Some(client) = platform.checked_sub(game::PLATFORM_IN_CLIENT) else {
            return;
        };
        let held = || guard(None, || store::held(client, self.table));
        let Some(before) = held().filter(|&held| held > 0) else {
            return;
        };
        // SAFETY: the game's own function with the client its loop runs on, on the thread that loop calls it from, and the way through the client was just read as the game's.
        unsafe { (self.empty)(client, 0) };
        let left = held().unwrap_or(0);
        guard((), || (self.policy.emptied)(Emptied { before, left }));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use acevo_sys::game::layout;

    use super::*;

    /// What the stand ins for the game's functions and the feature were told,
    /// in order.
    #[derive(Debug, PartialEq, Eq)]
    enum Told {
        Empty(usize),
        Feature(Emptied),
        Load(usize, usize, usize),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    fn tell(told: Told) {
        TOLD.lock().unwrap().push(told);
    }

    /// The store's count, which the way through the client ends at.
    static PICTURES: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "system-unwind" fn load(platform: usize, world: usize, asked: usize) {
        tell(Told::Load(platform, world, asked));
    }

    unsafe extern "system-unwind" fn empty(client: usize, _command: usize) {
        PICTURES.store(0, Ordering::SeqCst);
        tell(Told::Empty(client));
    }

    /// The count the feature fails on.
    const FAILS: u64 = 13;

    fn emptied(emptied: Emptied) {
        tell(Told::Feature(emptied));
        assert_ne!(emptied.before, FAILS, "the mod's own work failed");
    }

    const TABLE: usize = 0x7FF7_34BC_6F00;

    #[test]
    fn the_store_is_emptied_before_the_world_loads_where_it_has_pictures() {
        let installed = Installed {
            load,
            empty,
            table: TABLE,
            policy: Policy { emptied },
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(
            install(Policy { emptied }),
            Err(InstallError::AlreadyInstalled)
        ));
        let cave = Cave::reserve(Image::main().unwrap(), code::JUMP_LEN).unwrap();
        let ours: Load = on_load;
        cave.fill(&code::jump(ours as usize)).unwrap();
        // SAFETY: the cave jumps to a function of this type and lives as long as the process.
        let through = unsafe { std::mem::transmute::<usize, Load>(cave.address()) };

        let object = |at: usize, value: usize| {
            let mut words = vec![0_usize; at / 8 + 1];
            words[at / 8] = value;
            words
        };
        let interface = (&raw const PICTURES).addr() - layout::CAR_PICTURES;
        let holder = object(0, interface);
        let mut menu = object(layout::MENU_HOLDER, holder.as_ptr().addr());
        menu[0] = TABLE;
        let parts = object(layout::PARTS_MENU, menu.as_ptr().addr());
        let client = object(layout::CLIENT_PARTS, parts.as_ptr().addr());
        let client = client.as_ptr().addr();
        let platform = client + game::PLATFORM_IN_CLIENT;
        let load_world = |platform: usize, pictures: usize| {
            PICTURES.store(pictures, Ordering::SeqCst);
            // SAFETY: the objects above live past the call and are laid out as the game's.
            unsafe { through(platform, 2, 3) };
            std::mem::take(&mut *TOLD.lock().unwrap())
        };

        let gone = |before: u64| Told::Feature(Emptied { before, left: 0 });
        let loaded = |platform: usize| Told::Load(platform, 2, 3);
        assert_eq!(
            load_world(platform, 278),
            [Told::Empty(client), gone(278), loaded(platform)]
        );
        assert_eq!(load_world(platform, 0), [loaded(platform)]);
        // a client that is none, and the mod's own failure, never keep a world from loading
        for nowhere in [0, 8, game::PLATFORM_IN_CLIENT] {
            assert_eq!(load_world(nowhere, 278), [loaded(nowhere)]);
        }
        assert_eq!(
            load_world(platform, 13),
            [Told::Empty(client), gone(FAILS), loaded(platform)]
        );
    }
}
