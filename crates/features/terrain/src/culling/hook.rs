//! The free roam world's ground, at each known build's own spots. Once a
//! frame the game hands over the list of its ground tiles, each with a box
//! that is not its own, and it keeps the ground out of the test for hidden
//! things because of that box. Here a feature gets the list first and may
//! give each tile a true box, and the ground is let into the test. A list
//! that is still the one of the frame before is not packed again.

#![expect(
    unsafe_code,
    reason = "the hook this fix has in the game, and the functions of the game behind it"
)]

mod kept;
mod lists;
mod object;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use engine::guard::guard;
use engine::patch::{PatchError, code, overwrite};
use game::{Unknown, running};

use super::places::Places;
use kept::Kept;
pub use lists::{GroundTile, GroundTiles};
use lists::{Lists, Optional};
use object::{Corners, Object, Turn};

/// The game's own function the list is handed to, which sorts the tiles and
/// packs them into the object the card's list is made from. It may throw, and
/// an exception of its own passes through the mod's frame to the game's
/// handler.
type HandOver = unsafe extern "system-unwind" fn(
    object: *mut Object,
    share: f32,
    turn: *const Turn,
    corners: *const Corners,
    count: i32,
    places: *mut [f32; 3],
    rotations: *const Optional<[f32; 3]>,
    scales: *const Optional<[f32; 3]>,
    left_out: *const Optional<u8>,
    marks: *const Optional<u16>,
);

/// What a feature does with the tiles of a frame, on the game's thread, so
/// it answers at once.
pub type Policy = fn(&mut GroundTiles<'_>);

struct Installed {
    original: HandOver,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Who else gets to see each frame's tiles, for a development build.
static WATCHER: OnceLock<Policy> = OnceLock::new();

/// The tiles as they were packed last. The one job of a frame that lays out
/// the ground takes the lock, so it is never waited for.
static KEPT: Mutex<Kept> = Mutex::new(Kept::new());

/// Whether the game packs the ground in every frame, for a comparison.
static RESTS: AtomicBool = AtomicBool::new(false);

/// How many frames had their ground packed and how many had it already.
static PACKED: AtomicU64 = AtomicU64::new(0);
static LEFT: AtomicU64 = AtomicU64::new(0);

/// Why the ground is left as the game has it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} places its ground")]
    NotOnThisBuild(&'static str),
    #[error("the ground is already watched")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then hands each frame's ground tiles to
/// `policy` before the game takes them, and lets the ground into the test
/// for hidden things.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    let (image, version) = running()?;
    let ground = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    let spot = &ground.hand_over;
    image.check(&[
        spot.place(),
        (ground.exemption, &ground.exemption_bytes),
        (ground.box_height, &ground.box_height_bytes),
    ])?;
    let original = image.at(spot.thunk)?;
    // SAFETY: the thunk goes to the game's function that takes the lists, and the bytes checked around its call show each argument's place.
    let original = unsafe { std::mem::transmute::<usize, HandOver>(original) };
    if INSTALLED.set(Installed { original, policy }).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: HandOver = on_hand_over;
    spot.go_to_ours(image, ours as usize)?;
    // the jump past the test goes, so the ground takes the same way as every other object
    let [c0, c1, c2, c3, ..] = ground.exemption_bytes;
    overwrite(
        image,
        ground.exemption,
        &ground.exemption_bytes,
        &[c0, c1, c2, c3, code::NOP, code::NOP],
    )?;
    Ok(())
}

/// Shows `watcher` the tiles of each frame too, after the feature. Answers
/// whether it is the first to ask.
pub fn watch(watcher: Policy) -> bool {
    WATCHER.set(watcher).is_ok()
}

/// Has the game pack the ground in every frame, or no longer.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

/// How many frames had their ground packed, and how many had it already.
pub fn packed_and_left() -> (u64, u64) {
    (PACKED.load(Ordering::Relaxed), LEFT.load(Ordering::Relaxed))
}

/// What becomes of the ground of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Answer {
    /// It lies in the object already.
    Stays,
    /// The game packs it, and what comes of it is kept.
    Packs,
    /// The game packs it, and the mod does not know all that goes into it.
    Unknown,
}

unsafe extern "system-unwind" fn on_hand_over(
    object: *mut Object,
    share: f32,
    turn: *const Turn,
    corners: *const Corners,
    count: i32,
    places: *mut [f32; 3],
    rotations: *const Optional<[f32; 3]>,
    scales: *const Optional<[f32; 3]>,
    left_out: *const Optional<u8>,
    marks: *const Optional<u16>,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    let answer = guard(Answer::Unknown, || {
        let lists = Lists {
            count,
            places,
            rotations,
            scales,
            marks,
        };
        // SAFETY: the pointers are the game's own arguments, whose lists it filled on this thread and hands on only after this.
        if let Some(mut tiles) = unsafe { lists.tiles() } {
            (installed.policy)(&mut tiles);
            if let Some(watcher) = WATCHER.get() {
                watcher(&mut tiles);
            }
        }
        // SAFETY: null or the game's own argument.
        let is_turned = unsafe { turn.as_ref() }.is_none_or(Turn::is_there);
        // SAFETY: as above.
        let leaves_out = unsafe { left_out.as_ref() }.is_none_or(Optional::is_there);
        // a share under one draws lots, another one each time
        if is_turned || leaves_out || share < 1.0 || RESTS.load(Ordering::Relaxed) {
            return Answer::Unknown;
        }
        // SAFETY: as above.
        let Some(corners) = (unsafe { corners.as_ref() }) else {
            return Answer::Unknown;
        };
        // SAFETY: the same arguments, and nobody writes into the lists any more.
        let taken = unsafe { lists.taken(object.addr(), corners.box_of_one()) };
        let (Some(taken), Ok(mut kept)) = (taken, KEPT.try_lock()) else {
            return Answer::Unknown;
        };
        // SAFETY: the game's own argument, which this job alone writes into.
        let now = unsafe { Object::packed(object) };
        if now.is_some_and(|now| kept.holds(&taken, &now)) {
            return Answer::Stays;
        }
        kept.note(&taken);
        Answer::Packs
    });
    if answer == Answer::Stays {
        LEFT.fetch_add(1, Ordering::Relaxed);
        return;
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe {
        (installed.original)(
            object, share, turn, corners, count, places, rotations, scales, left_out, marks,
        );
    }
    PACKED.fetch_add(1, Ordering::Relaxed);
    if answer == Answer::Packs {
        guard((), || {
            // SAFETY: the game's own argument, which it has just packed the tiles into on this thread.
            let now = unsafe { Object::packed(object) };
            if let (Some(now), Ok(mut kept)) = (now, KEPT.try_lock()) {
                kept.packed(&now);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use engine::patch::{Cave, Image};

    use super::*;

    use super::object::made_up;

    /// What the stand in for the game's function was handed, the numbers and
    /// then the one tile's place and scale as they were by then.
    type Handed = ([usize; 9], f32, [f32; 3], [f32; 3]);

    static HANDED: Mutex<Vec<Handed>> = Mutex::new(Vec::new());

    /// The tests of this file share the hook, so they run one after the
    /// other.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    unsafe extern "system-unwind" fn original(
        object: *mut Object,
        share: f32,
        turn: *const Turn,
        corners: *const Corners,
        count: i32,
        places: *mut [f32; 3],
        rotations: *const Optional<[f32; 3]>,
        scales: *const Optional<[f32; 3]>,
        left_out: *const Optional<u8>,
        marks: *const Optional<u16>,
    ) {
        let numbers = [
            object.addr(),
            turn.addr(),
            corners.addr(),
            usize::try_from(count).unwrap(),
            places.addr(),
            rotations.addr(),
            scales.addr(),
            left_out.addr(),
            marks.addr(),
        ];
        // SAFETY: the tests below hand one place.
        let place = unsafe { places.read() };
        // SAFETY: the tests below hand one pair of a list and a flag.
        let scales = unsafe { scales.read() };
        // SAFETY: that list holds one scale.
        let scale = unsafe { scales.list.read() };
        let [x, y, z] = place.map(f32::to_bits);
        let row = [x, y, z, scale[1].to_bits(), 0, 0, 0, 0];
        let rows: &'static [[u32; 8]; 2] = Box::leak(Box::new([[1; 8], row]));
        // SAFETY: the object is one of the tests below, which nobody else holds during the call.
        let object = unsafe { &mut *object };
        object.fill([x; 6], &rows[..1], &rows[1..]);
        HANDED.lock().unwrap().push((numbers, share, place, scale));
    }

    fn policy(tiles: &mut GroundTiles<'_>) {
        for tile in tiles.iter_mut() {
            assert_eq!((tile.z, tile.level), (96.0, 2));
            *tile.lowest = 321.0;
            *tile.height = 0.25;
        }
    }

    /// The hook as a call of the game's reaches it.
    fn through() -> HandOver {
        static CAVE: OnceLock<usize> = OnceLock::new();
        let address = *CAVE.get_or_init(|| {
            assert!(INSTALLED.set(Installed { original, policy }).is_ok());
            let cave = Cave::reserve(Image::main().unwrap(), code::JUMP_LEN).unwrap();
            let ours: HandOver = on_hand_over;
            cave.fill(&code::jump(ours as usize)).unwrap();
            cave.address()
        });
        // SAFETY: the cave jumps to a function of this type and lives as long as the process.
        unsafe { std::mem::transmute::<usize, HandOver>(address) }
    }

    /// The game with a ground of one tile.
    struct Game {
        object: Object,
        share: f32,
        turn: Turn,
        corners: Corners,
        place: [f32; 3],
        leaves_out: u8,
    }

    impl Game {
        fn new() -> Game {
            Game {
                object: Object::empty(),
                share: 1.0,
                turn: made_up::turn(0),
                corners: made_up::CORNERS,
                place: [64.0, 0.0, 96.0],
                leaves_out: 0,
            }
        }

        /// One frame, in which the lists are made anew. Answers what reached
        /// the game's own function, and what the call was made with.
        fn frame(&mut self) -> (Vec<Handed>, [usize; 9]) {
            fn there<T>(list: &mut [T], there: u8) -> Optional<T> {
                Optional {
                    list: list.as_mut_ptr(),
                    there,
                }
            }
            let through = through();
            let mut places = [self.place];
            let mut turned = [[0.0; 3]];
            let rotations = there(&mut turned, 1);
            let mut scale = [[4.0_f32; 3]];
            let scales = there(&mut scale, 1);
            let left_out = there(&mut [], self.leaves_out);
            let mut mark = [0x0502_u16];
            let marks = there(&mut mark, 1);
            HANDED.lock().unwrap().clear();
            // SAFETY: every list holds the one tile the count names and lives past the call.
            unsafe {
                through(
                    &raw mut self.object,
                    self.share,
                    &raw const self.turn,
                    &raw const self.corners,
                    1,
                    places.as_mut_ptr(),
                    &raw const rotations,
                    &raw const scales,
                    &raw const left_out,
                    &raw const marks,
                );
            }
            let made_with = [
                (&raw const self.object).addr(),
                (&raw const self.turn).addr(),
                (&raw const self.corners).addr(),
                1,
                places.as_ptr().addr(),
                (&raw const rotations).addr(),
                (&raw const scales).addr(),
                (&raw const left_out).addr(),
                (&raw const marks).addr(),
            ];
            (std::mem::take(&mut HANDED.lock().unwrap()), made_with)
        }

        fn is_packed_in_a_frame(&mut self) -> bool {
            !self.frame().0.is_empty()
        }
    }

    #[test]
    fn a_call_reaches_the_feature_and_goes_on_with_every_argument() {
        let _alone = ONE_AT_A_TIME.lock().unwrap();
        let (handed, made_with) = Game::new().frame();
        assert_eq!(
            handed,
            [(made_with, 1.0, [64.0, 321.0, 96.0], [4.0, 0.25, 4.0])]
        );
    }

    #[test]
    fn a_ground_that_is_still_the_same_is_not_packed_again() {
        let _alone = ONE_AT_A_TIME.lock().unwrap();
        let before = packed_and_left();
        let mut game = Game::new();
        assert!(game.is_packed_in_a_frame());
        assert!(!game.is_packed_in_a_frame());
        assert!(!game.is_packed_in_a_frame());
        // the camera comes to another tile and stays there
        game.place[0] = 128.0;
        assert!(game.is_packed_in_a_frame());
        assert!(!game.is_packed_in_a_frame());
        // the world is a new one
        game.object.empty_it();
        assert!(game.is_packed_in_a_frame());
        assert!(!game.is_packed_in_a_frame());
        let after = packed_and_left();
        assert_eq!((after.0 - before.0, after.1 - before.1), (3, 4));
    }

    #[test]
    fn what_the_mod_does_not_know_is_packed_every_time() {
        let _alone = ONE_AT_A_TIME.lock().unwrap();
        let changes: [fn(&mut Game); 4] = [
            |game| game.share = 0.5,
            |game| game.turn = made_up::turn(1),
            |game| game.leaves_out = 1,
            |_| rest(true),
        ];
        for (index, change) in changes.into_iter().enumerate() {
            let mut game = Game::new();
            assert!(game.is_packed_in_a_frame(), "change {index}");
            change(&mut game);
            assert!(game.is_packed_in_a_frame(), "change {index}");
            assert!(game.is_packed_in_a_frame(), "change {index}");
            rest(false);
        }
    }
}
