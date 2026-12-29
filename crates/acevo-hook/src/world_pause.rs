//! The pause of the whole world, at each known build's own spots. As the
//! player goes on, the game lets the world run at once and builds its driving
//! screen meanwhile, which holds up frames under a car that drives. Here a
//! feature may have the world stand a while longer and says once a frame
//! whether it goes on now. The game's own function then lets it go on, on the
//! game's own thread, as it would have before.

use std::ffi::{CStr, c_char};
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use acevo_sys::game::world_pause::layout as place;
use acevo_sys::game::{self, DRIVING_PAGE, layout};

use crate::frame_end::{self, FrameEnd};
use crate::guard::guard;
use crate::pass_draws::take_over;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use crate::process::{read_memory, read_pointer};

/// Has the platform object's whole world stand or go on. It may throw, and an
/// exception of its own passes through the mod's frame to the game's handler.
type Set = unsafe extern "system-unwind" fn(platform: usize, stand: u8);

/// Waits until all open jobs of a count are done, and does others meanwhile.
/// It may throw as the call above.
type Jobs = unsafe extern "system-unwind" fn(jobs: usize, open: usize) -> usize;

/// Counts the letters of a text.
type Letters = unsafe extern "system-unwind" fn(text: usize) -> usize;

/// What a feature is asked and told, on the game's own thread, so it answers
/// at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The player goes on, over a world that stands. Answers whether it is to
    /// stand for longer.
    pub asked: fn() -> bool,
    /// Asked once a frame while it stands for longer. Answers whether it goes
    /// on now.
    pub goes_on: fn(Frame) -> bool,
    /// The game paused again or began another world, so this wait is over and
    /// the world stays as the game has it.
    pub forgotten: fn(),
}

/// A frame drawn while the world stands for longer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    /// How long it stood for the menu's engine.
    pub menu: Duration,
    /// Whether the driving screen has loaded since the player went on.
    pub loaded: bool,
}

/// Why the world goes on at once.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} lets its world go on")]
    NotOnThisBuild(&'static str),
    #[error("the pause of the world is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    FrameEnd(#[from] frame_end::InstallError),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

struct Installed {
    set: Set,
    menu: Jobs,
    letters: Letters,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// The platform object whose world stands for longer and the mode it was in,
/// or nought. The game's own thread alone uses both.
static HELD: AtomicUsize = AtomicUsize::new(0);
static MODE: AtomicUsize = AtomicUsize::new(0);

/// How long the frame under way stood for the menu's engine, in microseconds.
static MENU: AtomicU64 = AtomicU64::new(0);

/// Whether the driving screen has loaded, set by the helper of the game's that
/// runs the menu's engine.
static LOADED: AtomicBool = AtomicBool::new(false);

/// Checks the build and every byte, then asks `policy` as the player goes on.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let places = build
        .world_pause
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    image.check(&[
        (places.go_on.run, places.go_on.bytes),
        (places.set.at, &places.set.jump),
        (places.set.function, places.set.bytes),
        (places.menu.run, places.menu.bytes),
        (places.loaded.run, places.loaded.bytes),
    ])?;
    let address = |rva: usize| image.address(rva).ok_or(PatchError::OutOfReach);
    let (set, menu) = (address(places.set.function)?, address(places.menu.thunk)?);
    let letters = address(places.loaded.thunk)?;
    let installed = Installed {
        // SAFETY: the start of the game's function, whose bytes checked above take these two values and answer nothing.
        set: unsafe { std::mem::transmute::<usize, Set>(set) },
        // SAFETY: the thunk goes to the game's waiting for its jobs, and the bytes checked at the call show its two values.
        menu: unsafe { std::mem::transmute::<usize, Jobs>(menu) },
        // SAFETY: the jump goes to the C runtime's strlen, and the bytes checked at the call show the text.
        letters: unsafe { std::mem::transmute::<usize, Letters>(letters) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    frame_end::listen(on_frame_end)?;
    let (go_on, set): (Set, Set) = (on_go_on, on_set);
    let (menu, letters): (Jobs, Letters) = (on_menu, on_loaded);
    // the going on comes last, since the others only look on until then
    take_over(image, &places.set, set as usize)?;
    for (spot, ours) in [
        (&places.menu, menu as usize),
        (&places.loaded, letters as usize),
        (&places.go_on, go_on as usize),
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

/// The player goes on.
unsafe extern "system-unwind" fn on_go_on(platform: usize, stand: u8) {
    let Some(own) = INSTALLED.get() else {
        return;
    };
    // it goes on already, only later
    if platform != 0 && HELD.load(Ordering::Relaxed) == platform {
        return;
    }
    if let Some(mode) = mode(platform)
        && stands(platform)
        && guard(false, || (own.policy.asked)())
    {
        LOADED.store(false, Ordering::Relaxed);
        MENU.store(0, Ordering::Relaxed);
        MODE.store(mode, Ordering::Relaxed);
        HELD.store(platform, Ordering::Relaxed);
        return;
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (own.set)(platform, stand) };
}

/// The game pauses, or begins a world.
unsafe extern "system-unwind" fn on_set(platform: usize, stand: u8) {
    let Some(own) = INSTALLED.get() else {
        return;
    };
    if HELD.swap(0, Ordering::Relaxed) != 0 {
        guard((), || (own.policy.forgotten)());
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (own.set)(platform, stand) };
}

/// A frame waits for the menu's engine.
unsafe extern "system-unwind" fn on_menu(jobs: usize, open: usize) -> usize {
    let Some(own) = INSTALLED.get() else {
        return 0;
    };
    let start = (HELD.load(Ordering::Relaxed) != 0).then(Instant::now);
    // SAFETY: the game's own function with the arguments the game passed.
    let answer = unsafe { (own.menu)(jobs, open) };
    if let Some(start) = start {
        let took = u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX);
        MENU.store(took, Ordering::Relaxed);
    }
    answer
}

/// A page has loaded. On the game's helper that runs the menu's engine, so it
/// only takes note.
unsafe extern "system-unwind" fn on_loaded(address: usize) -> usize {
    let Some(own) = INSTALLED.get() else {
        return 0;
    };
    // SAFETY: the game is about to count the letters of this very text.
    if unsafe { drives(address) } {
        LOADED.store(true, Ordering::Relaxed);
    }
    // SAFETY: the game's own function with the argument the game passed.
    unsafe { (own.letters)(address) }
}

fn on_frame_end(_: &FrameEnd) {
    frame_ends();
}

/// Has the world go on where it stands for longer and the feature says so.
fn frame_ends() {
    let platform = HELD.load(Ordering::Relaxed);
    let Some(own) = INSTALLED.get().filter(|_| platform != 0) else {
        return;
    };
    if mode(platform) != Some(MODE.load(Ordering::Relaxed)) {
        HELD.store(0, Ordering::Relaxed);
        guard((), || (own.policy.forgotten)());
        return;
    }
    let frame = Frame {
        menu: Duration::from_micros(MENU.swap(0, Ordering::Relaxed)),
        loaded: LOADED.load(Ordering::Relaxed),
    };
    if guard(true, || (own.policy.goes_on)(frame)) {
        HELD.store(0, Ordering::Relaxed);
        // SAFETY: the game's own function with the arguments it was called with as the player went on, on the same thread, and the mode it lets go on is still the one there was. It hands the word to the same listeners that took the pause.
        unsafe { (own.set)(platform, 0) };
    }
}

/// Whether the physics may be paused and is. A server's never may, so its
/// world goes on behind the menus.
fn stands(platform: usize) -> bool {
    let physics = platform
        .checked_add(place::PLATFORM_PHYSICS)
        .and_then(read_pointer);
    let marked = |at: usize| {
        let mut mark = [0];
        physics
            .and_then(|physics| physics.checked_add(at))
            .is_some_and(|at| read_memory(at, &mut mark))
            && mark != [0]
    };
    marked(layout::PHYSICS_MAY_PAUSE) && marked(layout::PHYSICS_PAUSED)
}

/// The mode that is played, which another world changes.
fn mode(platform: usize) -> Option<usize> {
    read_pointer(platform.checked_add(place::PLATFORM_MODE)?)
}

/// Whether the page at this address is the driving screen.
///
/// # Safety
///
/// A text that ends with a nought lives there, or it is nought.
unsafe fn drives(address: usize) -> bool {
    let text = ptr::with_exposed_provenance::<c_char>(address);
    if text.is_null() {
        return false;
    }
    // SAFETY: as the caller's contract says.
    let text = unsafe { CStr::from_ptr(text) };
    text.to_bytes()
        .windows(DRIVING_PAGE.len())
        .any(|part| part == DRIVING_PAGE)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// What the stand ins for the game's functions and the feature were told,
    /// in order.
    #[derive(Debug, PartialEq, Eq)]
    enum Told {
        Set(usize, u8),
        Menu(usize, usize),
        Letters(String),
        Asked,
        Frame { menu: bool, loaded: bool },
        Forgotten,
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    fn tell(told: Told) {
        TOLD.lock().unwrap().push(told);
    }

    fn told() -> Vec<Told> {
        std::mem::take(&mut *TOLD.lock().unwrap())
    }

    unsafe extern "system-unwind" fn set(platform: usize, stand: u8) {
        tell(Told::Set(platform, stand));
    }

    /// Takes a while where `open` says so.
    unsafe extern "system-unwind" fn menu(jobs: usize, open: usize) -> usize {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(open as u64) {
            std::hint::spin_loop();
        }
        tell(Told::Menu(jobs, open));
        jobs + open
    }

    unsafe extern "system-unwind" fn letters(text: usize) -> usize {
        // SAFETY: the test hands over a text that ends with a nought.
        let text = unsafe { CStr::from_ptr(ptr::with_exposed_provenance::<c_char>(text)) };
        tell(Told::Letters(text.to_str().unwrap().to_owned()));
        text.count_bytes()
    }

    /// What the feature answers next, a nought for no, one for yes and two for
    /// a failure of its own.
    static WAITS: AtomicUsize = AtomicUsize::new(1);
    static GOES_ON: AtomicUsize = AtomicUsize::new(0);

    fn answer(of: &AtomicUsize) -> bool {
        match of.load(Ordering::SeqCst) {
            0 => false,
            1 => true,
            _ => panic!("the mod's own work failed"),
        }
    }

    const POLICY: Policy = Policy {
        asked: || {
            tell(Told::Asked);
            answer(&WAITS)
        },
        goes_on: |frame| {
            tell(Told::Frame {
                menu: frame.menu >= Duration::from_millis(3),
                loaded: frame.loaded,
            });
            answer(&GOES_ON)
        },
        forgotten: || tell(Told::Forgotten),
    };

    /// A platform object with a mode and a physics, laid out as the game's.
    struct Platform {
        words: Vec<usize>,
        physics: Vec<u8>,
    }

    impl Platform {
        fn new(may: u8, paused: u8) -> Platform {
            let mut physics = vec![0; layout::PHYSICS_PAUSED + 1];
            physics[layout::PHYSICS_MAY_PAUSE] = may;
            physics[layout::PHYSICS_PAUSED] = paused;
            let mut words = vec![0; place::PLATFORM_MODE / 8 + 1];
            words[place::PLATFORM_PHYSICS / 8] = physics.as_ptr().expose_provenance();
            words[place::PLATFORM_MODE / 8] = 0x10_0000;
            Platform { words, physics }
        }

        fn at(&self) -> usize {
            self.words.as_ptr().expose_provenance()
        }
    }

    fn goes_on(platform: usize) -> Vec<Told> {
        // SAFETY: the stand in only takes note, and the platform is the test's.
        unsafe { on_go_on(platform, 0) };
        told()
    }

    /// A frame that waits so many milliseconds for the menu.
    fn frame(menu: usize) -> Vec<Told> {
        // SAFETY: the stand in only takes note.
        assert_eq!(unsafe { on_menu(5, menu) }, 5 + menu);
        assert_eq!(told(), [Told::Menu(5, menu)]);
        frame_ends();
        told()
    }

    fn page(address: &CStr) {
        // SAFETY: the text outlives the call.
        let letters = unsafe { on_loaded(address.as_ptr().expose_provenance()) };
        assert_eq!(letters, address.count_bytes());
        let address = address.to_str().unwrap().to_owned();
        assert_eq!(told(), [Told::Letters(address)]);
    }

    const HUD: &CStr = c"coui://uiresources/hud.html";

    fn seen(menu: bool, loaded: bool) -> Told {
        Told::Frame { menu, loaded }
    }

    #[test]
    fn the_world_stands_until_the_feature_lets_it_go_on() {
        INSTALLED.get_or_init(|| Installed {
            set,
            menu,
            letters,
            policy: POLICY,
        });
        assert!(matches!(
            install(POLICY),
            Err(InstallError::AlreadyInstalled)
        ));
        let mut world = Platform::new(1, 1);
        let at = world.at();
        // nobody is asked before the player goes on
        assert_eq!(frame(0), []);
        // a page from before says nothing
        page(HUD);
        assert_eq!(goes_on(at), [Told::Asked]);
        assert_eq!(frame(0), [seen(false, false)]);
        page(c"coui://uiresources/ingame.html");
        assert_eq!(frame(4), [seen(true, false)]);
        page(HUD);
        assert_eq!(frame(4), [seen(true, true)]);
        // each frame has a time of its own, also one that waits for no menu
        frame_ends();
        assert_eq!(told(), [seen(false, true)]);
        // going on twice changes nothing
        assert_eq!(goes_on(at), []);
        assert_eq!(frame(0), [seen(false, true)]);
        GOES_ON.store(1, Ordering::SeqCst);
        assert_eq!(frame(0), [seen(false, true), Told::Set(at, 0)]);
        assert_eq!(frame(0), []);

        // the next time the page has to load anew, and a failure of the
        // feature's lets the world go on
        assert_eq!(goes_on(at), [Told::Asked]);
        GOES_ON.store(2, Ordering::SeqCst);
        assert_eq!(frame(0), [seen(false, false), Told::Set(at, 0)]);
        GOES_ON.store(0, Ordering::SeqCst);

        // the game pauses again
        assert_eq!(goes_on(at), [Told::Asked]);
        // SAFETY: the stand in only takes note.
        unsafe { on_set(at, 1) };
        assert_eq!(told(), [Told::Forgotten, Told::Set(at, 1)]);
        assert_eq!(frame(0), []);
        // SAFETY: as above.
        unsafe { on_set(at, 1) };
        assert_eq!(told(), [Told::Set(at, 1)]);

        // another world
        assert_eq!(goes_on(at), [Told::Asked]);
        world.words[place::PLATFORM_MODE / 8] = 0x20_0000;
        assert_eq!(frame(0), [Told::Forgotten]);
        assert_eq!(frame(0), []);

        // a feature that does not want it, and one that fails
        for waits in [0, 2] {
            WAITS.store(waits, Ordering::SeqCst);
            assert_eq!(goes_on(at), [Told::Asked, Told::Set(at, 0)]);
            assert_eq!(frame(0), []);
        }
        WAITS.store(1, Ordering::SeqCst);

        // a world that does not stand, one on a server among them, and a
        // platform that is none
        for (may, paused) in [(0, 1), (1, 0), (0, 0)] {
            let world = Platform::new(may, paused);
            assert_eq!(goes_on(world.at()), [Told::Set(world.at(), 0)]);
            assert_eq!(world.physics[layout::PHYSICS_PAUSED], paused);
        }
        for nowhere in [0, 8, usize::MAX] {
            assert_eq!(goes_on(nowhere), [Told::Set(nowhere, 0)]);
        }
        assert_eq!(frame(0), []);
    }

    #[test]
    fn only_the_driving_screen_is_one() {
        for (address, own) in [
            (HUD, true),
            (c"coui://uiresources/hud.html?lang=en", true),
            (c"coui://uiresources/ingame.html", false),
            (c"coui://uiresources/custom/hud/display", false),
            (c"", false),
        ] {
            // SAFETY: the text outlives the call.
            let drives = unsafe { drives(address.as_ptr().expose_provenance()) };
            assert_eq!(drives, own, "{address:?}");
        }
        // SAFETY: nothing is read where there is no text.
        assert!(!unsafe { drives(0) });
    }

    #[test]
    fn a_game_nobody_knows_goes_on_by_itself() {
        // the test's own program is none of the game's builds
        let places = game::V0_10_2.world_pause.as_ref().unwrap();
        assert!(
            !Image::main()
                .unwrap()
                .holds(places.set.at, &places.set.jump)
        );
    }
}
