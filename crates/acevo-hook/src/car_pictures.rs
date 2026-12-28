//! The game's store of car pictures, at each known build's own spots. The car
//! selection fills it with one picture for each car model, and the game
//! empties it before a race and not before free roam. A garage and
//! the map of free roam fill it too, and nothing empties it as the drive goes
//! on. Here a feature has the game empty it as any world begins to
//! load and once the driving screen has opened. A helper of the game's says
//! that it has, and the main loop empties the store in its next frame, on the
//! thread the game's own emptying runs on. The map shows none of the pictures
//! and its own pieces wait behind them, so for it they are left out.

mod page;
mod store;

use std::ptr;
use std::slice;
use std::sync::OnceLock;

use acevo_sys::game::{self, CarPictures};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite, redirect_call};

/// The game's first call in the load of a world, with the platform object,
/// the world there is and what is to be loaded. It may throw, and an
/// exception of its own passes through the mod's frame to the game's handler.
type Load = unsafe extern "system-unwind" fn(platform: usize, world: usize, asked: usize);

/// The game's keeping of the address of a page that has loaded, `length`
/// bytes at `address`, in a string of its own, which it answers. It may throw
/// as the call above.
type Keep = unsafe extern "system-unwind" fn(string: usize, address: usize, length: usize) -> usize;

/// A step of the game's main loop, with the client and two of the loop's
/// times. It may throw as the calls above.
type Frame = unsafe extern "system-unwind" fn(client: usize, passed: usize, now: usize);

/// The game's copying of the state its menu tells into the one it keeps. It
/// may throw as the calls above.
type Copy = unsafe extern "system-unwind" fn(kept: usize, told: usize);

/// The game's loading of one car model's picture into the store. It may throw
/// as the calls above.
type Picture = unsafe extern "system-unwind" fn(client: usize, asked: usize);

/// The game's own emptying of the store, which looks at nothing of the
/// command it is handed. It may throw as the calls above.
type Empty = unsafe extern "system-unwind" fn(client: usize, command: usize);

/// What a feature hears, on the game's own thread, so it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The game emptied a store that had some pictures.
    pub emptied: fn(Emptied),
    /// One picture the map asked for was left out.
    pub left_out: fn(),
    /// The game is about to load one, as it does for all its cars in a row.
    pub loads: fn(),
}

/// What the store was emptied for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occasion {
    /// A world begins to load.
    World,
    /// The driving screen has opened, as a garage, the map or the pause is
    /// left.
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
    keep: Keep,
    frame: Frame,
    copy: Copy,
    picture: Picture,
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
/// each world begins to load and once the driving screen has opened, and
/// leaves out what the map asks for.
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
    let keep = address(places.page.thunk)?;
    let frame = address(places.frame.thunk)?;
    let copy = address(places.state_thunk)?;
    let picture = address(places.picture.thunk)?;
    let empty = address(places.empty)?;
    let installed = Installed {
        // SAFETY: the thunk goes to the first call of a world's load, and the bytes checked before it show its arguments.
        load: unsafe { std::mem::transmute::<usize, Load>(load) },
        // SAFETY: the thunk goes to the string's own taking over of bytes, and the bytes checked at the call show the string, the bytes and how many.
        keep: unsafe { std::mem::transmute::<usize, Keep>(keep) },
        // SAFETY: the thunk goes to a step of the main loop, and the bytes checked at the call show its three arguments and that nothing reads an answer.
        frame: unsafe { std::mem::transmute::<usize, Frame>(frame) },
        // SAFETY: the thunk goes to the copying of a state, and the bytes checked before the jump to it show the two states.
        copy: unsafe { std::mem::transmute::<usize, Copy>(copy) },
        // SAFETY: the thunk goes to the loading of one picture, and the bytes checked at the call show its two arguments and that nothing reads an answer.
        picture: unsafe { std::mem::transmute::<usize, Picture>(picture) },
        // SAFETY: the thunk goes to the game's handler that empties the store, whose bytes checked above take the client alone.
        empty: unsafe { std::mem::transmute::<usize, Empty>(empty) },
        table: address(places.table)?,
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (load, keep, frame): (Load, Keep, Frame) = (on_load, on_keep, on_frame);
    let (copy, picture): (Copy, Picture) = (on_copy, on_picture);
    // the state first, so no picture is asked for before the page is known
    take_over(image, places, copy as usize)?;
    for (spot, ours) in [
        (&places.load, load as usize),
        (&places.frame, frame as usize),
        (&places.page, keep as usize),
        (&places.picture, picture as usize),
    ] {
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

/// Points the jump to the copying of a state at `ours`.
fn take_over(image: Image, places: &CarPictures, ours: usize) -> Result<(), PatchError> {
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    cave.fill(&code::jump(ours))?;
    let jump = places
        .state
        .checked_add(CarPictures::STATE_JUMP)
        .ok_or(PatchError::OutOfReach)?;
    let at = image.address(jump).ok_or(PatchError::OutOfReach)?;
    // the jump differs from a call in its first byte alone
    let [_, d0, d1, d2, d3] = code::call(at, cave.address()).ok_or(PatchError::OutOfReach)?;
    let [.., e9, o0, o1, o2, o3] = places.state_bytes;
    overwrite(image, jump, &[e9, o0, o1, o2, o3], &[e9, d0, d1, d2, d3])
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
        (places.page.run, places.page.bytes),
        (places.name, &places.name_bytes),
        (places.frame.run, places.frame.bytes),
        (places.state, &places.state_bytes),
        (places.menu_name, &places.menu_name_bytes),
        (places.picture.run, places.picture.bytes),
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

/// On the game's helper that runs the menu's engine, so it only takes note.
unsafe extern "system-unwind" fn on_keep(string: usize, address: usize, length: usize) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return string;
    };
    if address != 0 {
        // SAFETY: the game just counted these bytes and is about to copy them.
        let bytes =
            unsafe { slice::from_raw_parts(ptr::with_exposed_provenance::<u8>(address), length) };
        page::loaded(bytes);
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.keep)(string, address, length) }
}

unsafe extern "system-unwind" fn on_frame(client: usize, passed: usize, now: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    if page::opened() {
        installed.empty_store(Some(client), Occasion::Drive);
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.frame)(client, passed, now) };
}

/// On the game's helper that runs the menu's engine, so it only takes note.
unsafe extern "system-unwind" fn on_copy(kept: usize, told: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    page::told(told);
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.copy)(kept, told) };
}

unsafe extern "system-unwind" fn on_picture(client: usize, asked: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    if page::is_the_map() {
        guard((), || (installed.policy.left_out)());
        return;
    }
    guard((), || (installed.policy.loads)());
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.picture)(client, asked) };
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
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, MutexGuard};

    use acevo_sys::game::layout;

    use super::*;

    /// What the stand ins for the game's functions and the feature were told,
    /// in order.
    #[derive(Debug, PartialEq, Eq)]
    enum Told {
        Empty(usize),
        Feature(Emptied),
        Load(usize, usize, usize),
        Keep(usize, String),
        Frame(usize, usize, usize),
        Copy(usize, usize),
        Picture(usize, usize),
        LeftOut,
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

    unsafe extern "system-unwind" fn keep(string: usize, address: usize, length: usize) -> usize {
        let bytes = if address == 0 {
            &[]
        } else {
            // SAFETY: the test hands over an address of this length.
            unsafe { slice::from_raw_parts(ptr::with_exposed_provenance(address), length) }
        };
        tell(Told::Keep(
            string,
            String::from_utf8(bytes.to_vec()).unwrap(),
        ));
        string
    }

    unsafe extern "system-unwind" fn frame(client: usize, passed: usize, now: usize) {
        tell(Told::Frame(client, passed, now));
    }

    unsafe extern "system-unwind" fn copy(kept: usize, told: usize) {
        tell(Told::Copy(kept, told));
    }

    unsafe extern "system-unwind" fn picture(client: usize, asked: usize) {
        tell(Told::Picture(client, asked));
    }

    unsafe extern "system-unwind" fn empty(client: usize, _command: usize) {
        PICTURES.store(0, Ordering::SeqCst);
        tell(Told::Empty(client));
    }

    /// Which picture left out the feature fails on.
    static LEFT_OUT: AtomicUsize = AtomicUsize::new(0);

    fn left_out() {
        tell(Told::LeftOut);
        let before = LEFT_OUT.fetch_add(1, Ordering::SeqCst);
        assert_ne!(before, 1, "the mod's own work failed");
    }

    /// How many pictures the feature was told are loaded. It fails on the
    /// second.
    static LOADS: AtomicUsize = AtomicUsize::new(0);

    fn loads() {
        let before = LOADS.fetch_add(1, Ordering::SeqCst);
        assert_ne!(before, 1, "the mod's own work failed");
    }

    const POLICY: Policy = Policy {
        emptied,
        left_out,
        loads,
    };

    /// The count the feature fails on.
    const FAILS: u64 = 13;

    fn emptied(emptied: Emptied) {
        tell(Told::Feature(emptied));
        assert_ne!(emptied.before, FAILS, "the mod's own work failed");
    }

    const TABLE: usize = 0x7FF7_34BC_6F00;

    /// Held by the test whose calls go into `TOLD`.
    static TURN: Mutex<()> = Mutex::new(());

    /// The stand ins in the game's place.
    fn stand_in() -> MutexGuard<'static, ()> {
        let turn = TURN.lock().unwrap();
        INSTALLED.get_or_init(|| Installed {
            load,
            keep,
            frame,
            copy,
            picture,
            empty,
            table: TABLE,
            policy: POLICY,
        });
        turn
    }

    /// A page of this address loads, which the game keeps the address of.
    fn page_loads(address: &str) {
        let on_page: Keep = on_keep;
        let at = address.as_ptr().expose_provenance();
        // SAFETY: the address outlives the call.
        assert_eq!(unsafe { on_page(5, at, address.len()) }, 5);
        let told = std::mem::take(&mut *TOLD.lock().unwrap());
        assert_eq!(told, [Told::Keep(5, address.to_owned())]);
    }

    #[test]
    fn what_the_map_asks_for_is_left_out() {
        let _turn = stand_in();
        // the menu says which page it shows, which the game still copies
        let (on_state, on_one): (Copy, Picture) = (on_copy, on_picture);
        let says = |state: usize| {
            // SAFETY: the state is laid out as the menu's or is none, and the stand in only takes note.
            unsafe { on_state(9, state) };
            let told = std::mem::take(&mut *TOLD.lock().unwrap());
            assert_eq!(told, [Told::Copy(9, state)]);
        };
        let shows = |name: &str| says(page::tests::State::new(name, false).at());
        let one_picture = || {
            // SAFETY: the stand in only takes note.
            unsafe { on_one(3, 4) };
            std::mem::take(&mut *TOLD.lock().unwrap())
        };
        let loaded = [Told::Picture(3, 4)];
        assert_eq!(one_picture(), loaded);
        shows("freeroam-map");
        // the feature fails on the second, which changes nothing
        for _ in 0..3 {
            assert_eq!(one_picture(), [Told::LeftOut]);
        }
        shows("garage-freeroam");
        assert_eq!(one_picture(), loaded);
        // a page that has just loaded has not said yet what it shows, and a state that is none says nothing
        shows("freeroam-map");
        page_loads("coui://uiresources/ingame.html");
        assert_eq!(one_picture(), loaded);
        shows("freeroam-map");
        says(0);
        assert_eq!(one_picture(), loaded);
        // the feature hears of each one that is loaded and of none that is left out
        assert_eq!(LOADS.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn the_store_is_emptied_where_it_has_pictures_as_a_world_loads_and_as_a_drive_begins() {
        let _turn = stand_in();
        assert!(matches!(
            install(POLICY),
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

        let (on_page, on_frame): (Keep, Frame) = (on_keep, on_frame);
        let next_frame = |client: usize, pictures: usize| {
            PICTURES.store(pictures, Ordering::SeqCst);
            // SAFETY: the objects above live past the call and are laid out as the game's.
            unsafe { on_frame(client, 6, 7) };
            std::mem::take(&mut *TOLD.lock().unwrap())
        };
        let went_on = |client: usize| Told::Frame(client, 6, 7);
        let began = |before: u64| went(Occasion::Drive, before);
        // as the game's own log has them
        for (address, drives) in [
            ("coui://uiresources/hud.html", true),
            ("coui://uiresources/ingame.html", false),
            ("coui://uiresources/menu.html", false),
            ("coui://uiresources/custom/hud/display", false),
            ("/hud.htm", false),
            ("", false),
        ] {
            page_loads(address);
            if drives {
                let wanted = [Told::Empty(client), began(278), went_on(client)];
                assert_eq!(next_frame(client, 278), wanted);
            }
            // once for each opening
            assert_eq!(next_frame(client, 278), [went_on(client)], "{address}");
        }
        // SAFETY: nothing is read where there is no address.
        assert_eq!(unsafe { on_page(5, 0, 27) }, 5);
        assert_eq!(
            next_frame(client, 278),
            [Told::Keep(5, String::new()), went_on(client)]
        );
        page_loads("coui://uiresources/hud.html");
        assert_eq!(next_frame(client, 0), [went_on(client)]);
        page_loads("coui://uiresources/hud.html");
        assert_eq!(next_frame(0, 278), [went_on(0)]);
        page_loads("coui://uiresources/hud.html");
        assert_eq!(
            next_frame(client, 13),
            [Told::Empty(client), began(FAILS), went_on(client)]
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
