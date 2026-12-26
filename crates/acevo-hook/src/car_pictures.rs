//! The game's store of car pictures, at each known build's own spots. The car
//! selection fills it with one picture for each car model, and the game
//! empties it before a race and not before free roam (BUG-022), nor as a
//! garage of free roam is left, which has a car selection too (BUG-042). Here
//! a feature has the game empty it as any world begins to load and as the
//! driving screen opens. The game's own emptying runs in the same loop on the
//! same thread as both.

mod screen;
mod store;

use std::sync::OnceLock;

use acevo_sys::game::{self, CarPictures, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// The game's first call in the load of a world, with the platform object,
/// the world there is and what is to be loaded. It may throw, and an
/// exception of its own passes through the mod's frame to the game's handler.
type Load = unsafe extern "system-unwind" fn(platform: usize, world: usize, asked: usize);

/// The game's making of a text of the screen it was told to open, with room
/// for a string, which it answers. It may throw as the call above.
type Tell = unsafe extern "system-unwind" fn(screen: usize, text: usize) -> usize;

/// The game's own emptying of the store, which looks at nothing of the
/// command it is handed. It may throw as the calls above.
type Empty = unsafe extern "system-unwind" fn(client: usize, command: usize);

/// What a feature hears, on the game's own thread, so it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The game emptied a store that had some pictures.
    pub emptied: fn(Emptied),
}

/// What the store was emptied for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occasion {
    /// A world begins to load.
    World,
    /// The driving screen opens, as a garage is left.
    Drive,
}

/// One emptying of the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emptied {
    pub occasion: Occasion,
    /// The pictures it had before.
    pub before: u64,
    /// The ones it still has.
    pub left: u64,
}

struct Installed {
    load: Load,
    tell: Tell,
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
/// each world begins to load and as the driving screen opens.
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
    check(image, places)?;
    let address = |rva: usize| image.address(rva).ok_or(PatchError::OutOfReach);
    let load = address(places.load.thunk)?;
    let tell = address(places.text.thunk)?;
    let empty = address(places.empty)?;
    let installed = Installed {
        // SAFETY: the thunk goes to the first call of a world's load, and the bytes checked before it show its arguments.
        load: unsafe { std::mem::transmute::<usize, Load>(load) },
        // SAFETY: the thunk goes to the maker of the text, and the bytes checked at the call and in it show the screen, the room for the string and the answer.
        tell: unsafe { std::mem::transmute::<usize, Tell>(tell) },
        // SAFETY: the thunk goes to the game's handler that empties the store, whose bytes checked above take the client alone.
        empty: unsafe { std::mem::transmute::<usize, Empty>(empty) },
        table: address(places.table)?,
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (load, tell): (Load, Tell) = (on_load, on_tell);
    for (spot, ours) in [(&places.load, load as usize), (&places.text, tell as usize)] {
        let cave = Cave::reserve(image, code::JUMP_LEN)?;
        cave.fill(&code::jump(ours))?;
        let call = spot
            .run
            .checked_add(spot.call_at)
            .ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, spot.thunk, cave.address())?;
    }
    Ok(())
}

fn check(image: Image, places: &CarPictures) -> Result<(), PatchError> {
    image.check(&[
        (places.load.run, places.load.bytes),
        (places.empty, &places.empty_bytes),
        (places.code, &places.code_bytes),
        (places.parts, &places.parts_bytes),
        (places.menu, &places.menu_bytes),
        (places.entry, &places.entry_bytes),
        (places.interface, &places.interface_bytes),
        (places.count, &places.count_bytes),
        (places.screen, &places.screen_bytes),
        (places.text.run, places.text.bytes),
        (places.text.thunk, &places.text_thunk_bytes),
        (places.string, &places.string_bytes),
    ])
}

unsafe extern "system-unwind" fn on_load(platform: usize, world: usize, asked: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    installed.empty_store(
        platform.checked_sub(game::PLATFORM_IN_CLIENT),
        Occasion::World,
    );
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.load)(platform, world, asked) };
}

unsafe extern "system-unwind" fn on_tell(screen: usize, text: usize) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return text;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    let made = unsafe { (installed.tell)(screen, text) };
    // SAFETY: the game's function just made the string it answers, and the game reads it next.
    if unsafe { screen::is_the_drive(made) } {
        installed.empty_store(screen.checked_sub(layout::CLIENT_SCREEN), Occasion::Drive);
    }
    made
}

impl Installed {
    /// Has the game empty the store where it has any picture.
    fn empty_store(&self, client: Option<usize>, occasion: Occasion) {
        let Some(client) = client else {
            return;
        };
        let held = || guard(None, || store::held(client, self.table));
        let Some(before) = held().filter(|&held| held > 0) else {
            return;
        };
        // SAFETY: the game's own function with the client its loop runs on, on the thread that loop calls it from, and the way through the client was just read as the game's.
        unsafe { (self.empty)(client, 0) };
        let left = held().unwrap_or(0);
        let emptied = Emptied {
            occasion,
            before,
            left,
        };
        guard((), || (self.policy.emptied)(emptied));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// What the stand ins for the game's functions and the feature were told,
    /// in order.
    #[derive(Debug, PartialEq, Eq)]
    enum Told {
        Empty(usize),
        Feature(Emptied),
        Load(usize, usize, usize),
        Text(usize),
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

    /// What the game says of the screen it opens.
    static SCREEN: Mutex<&str> = Mutex::new("");

    unsafe extern "system-unwind" fn text(screen: usize, room: usize) -> usize {
        let string = screen::tests::string(*SCREEN.lock().unwrap());
        // SAFETY: the test hands over room for a string.
        unsafe { std::ptr::with_exposed_provenance_mut::<[usize; 4]>(room).write(string) };
        tell(Told::Text(screen));
        room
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
    fn the_store_is_emptied_where_it_has_pictures_as_a_world_loads_and_as_a_drive_begins() {
        let installed = Installed {
            load,
            tell: text,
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

        let went = |occasion: Occasion, before: u64| {
            Told::Feature(Emptied {
                occasion,
                before,
                left: 0,
            })
        };
        let gone = |before: u64| went(Occasion::World, before);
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

        let ours: Tell = on_tell;
        let screen = client + layout::CLIENT_SCREEN;
        let open = |screen: usize, said: &'static str, pictures: usize| {
            PICTURES.store(pictures, Ordering::SeqCst);
            *SCREEN.lock().unwrap() = said;
            let mut room = [0_usize; 4];
            let at = room.as_mut_ptr().expose_provenance();
            // SAFETY: the objects above live past the call and are laid out as the game's, and there is room for the string.
            assert_eq!(unsafe { ours(screen, at) }, at);
            // the game still gets its text
            assert_eq!(room[2], said.len());
            std::mem::take(&mut *TOLD.lock().unwrap())
        };
        let drive = r#"command: "goto" parameters: "hud.html" parameters: "main/main""#;
        let began = |before: u64| went(Occasion::Drive, before);
        assert_eq!(
            open(screen, drive, 278),
            [Told::Text(screen), Told::Empty(client), began(278)]
        );
        assert_eq!(open(screen, drive, 0), [Told::Text(screen)]);
        let garage = r#"command: "GotoGarage""#;
        assert_eq!(open(screen, garage, 278), [Told::Text(screen)]);
        for nowhere in [0, 8, layout::CLIENT_SCREEN] {
            assert_eq!(open(nowhere, drive, 278), [Told::Text(nowhere)]);
        }
        assert_eq!(
            open(screen, drive, 13),
            [Told::Text(screen), Told::Empty(client), began(FAILS)]
        );
    }

    #[test]
    fn a_game_nobody_knows_keeps_its_pictures() {
        // the test's own program is none of the game's builds
        let places = game::V0_10_2.car_pictures.as_ref().unwrap();
        assert!(matches!(
            check(Image::main().unwrap(), places),
            Err(PatchError::BytesDiffer { rva }) if rva == places.load.run
        ));
    }
}
