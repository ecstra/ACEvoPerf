//! The free roam world's ground, at each known build's own spots. Once a
//! frame the game hands over the list of its ground tiles, each with a box
//! that is not its own, and it keeps the ground out of the test for hidden
//! things because of that box. Here a feature gets the list first and may
//! give each tile a true box, and the ground is let into the test.

mod lists;

use std::sync::OnceLock;

use acevo_sys::game;

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite, redirect_call};

pub use lists::{GroundTile, GroundTiles};
use lists::{Lists, Optional};

/// The game's own function the list is handed to. It may throw, and an
/// exception of its own passes through the mod's frame to the game's handler.
type HandOver = unsafe extern "system-unwind" fn(
    builder: usize,
    one: f32,
    first: usize,
    second: usize,
    count: i32,
    places: *mut [f32; 3],
    rotations: usize,
    scales: *const Optional<[f32; 3]>,
    left_out: usize,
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

/// Why the ground is left as the game has it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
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
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let ground = build
        .ground
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let spot = &ground.hand_over;
    image.check(&[
        (spot.run, spot.bytes),
        (ground.exemption, &ground.exemption_bytes),
        (ground.box_height, &ground.box_height_bytes),
    ])?;
    let original = image.address(spot.thunk).ok_or(PatchError::OutOfReach)?;
    // SAFETY: the thunk goes to the game's function that takes the lists, and the bytes checked around its call show each argument's place.
    let original = unsafe { std::mem::transmute::<usize, HandOver>(original) };
    if INSTALLED.set(Installed { original, policy }).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    let ours: HandOver = on_hand_over;
    cave.fill(&code::jump(ours as usize))?;
    let call = spot
        .run
        .checked_add(spot.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, spot.thunk, cave.address())?;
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

unsafe extern "system-unwind" fn on_hand_over(
    builder: usize,
    one: f32,
    first: usize,
    second: usize,
    count: i32,
    places: *mut [f32; 3],
    rotations: usize,
    scales: *const Optional<[f32; 3]>,
    left_out: usize,
    marks: *const Optional<u16>,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    guard((), || {
        let lists = Lists {
            count,
            places,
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
    });
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe {
        (installed.original)(
            builder, one, first, second, count, places, rotations, scales, left_out, marks,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// What the stand in for the game's function was handed, the numbers and
    /// then the one tile's place and scale as they were by then.
    type Handed = ([usize; 8], f32, [f32; 3], [f32; 3]);

    static HANDED: Mutex<Vec<Handed>> = Mutex::new(Vec::new());

    unsafe extern "system-unwind" fn original(
        builder: usize,
        one: f32,
        first: usize,
        second: usize,
        count: i32,
        places: *mut [f32; 3],
        rotations: usize,
        scales: *const Optional<[f32; 3]>,
        left_out: usize,
        marks: *const Optional<u16>,
    ) {
        let numbers = [
            builder,
            first,
            second,
            usize::try_from(count).unwrap(),
            rotations,
            left_out,
            scales.addr(),
            marks.addr(),
        ];
        // SAFETY: the test below hands one place.
        let place = unsafe { places.read() };
        // SAFETY: the test below hands one pair of a list and a flag.
        let scales = unsafe { scales.read() };
        // SAFETY: that list holds one scale.
        let scale = unsafe { scales.list.read() };
        HANDED.lock().unwrap().push((numbers, one, place, scale));
    }

    fn policy(tiles: &mut GroundTiles<'_>) {
        for tile in tiles.iter_mut() {
            assert_eq!((tile.x, tile.z, tile.level), (64.0, 96.0, 2));
            *tile.lowest = 321.0;
            *tile.height = 0.25;
        }
    }

    #[test]
    fn a_call_reaches_the_feature_and_goes_on_with_every_argument() {
        assert!(INSTALLED.set(Installed { original, policy }).is_ok());
        let cave = Cave::reserve(Image::main().unwrap(), code::JUMP_LEN).unwrap();
        let ours: HandOver = on_hand_over;
        cave.fill(&code::jump(ours as usize)).unwrap();
        // SAFETY: the cave jumps to a function of this type and lives as long as the process.
        let through = unsafe { std::mem::transmute::<usize, HandOver>(cave.address()) };

        let mut places = [[64.0, 0.0, 96.0]];
        let mut scale = [[4.0_f32; 3]];
        let mut mark = [0x0502_u16];
        let scales = Optional {
            list: scale.as_mut_ptr(),
            there: 1,
        };
        let marks = Optional {
            list: mark.as_mut_ptr(),
            there: 1,
        };
        // SAFETY: every list holds the one tile the count names and lives past the call.
        unsafe {
            through(
                11,
                1.0,
                12,
                13,
                1,
                places.as_mut_ptr(),
                14,
                &raw const scales,
                15,
                &raw const marks,
            );
        }
        let addresses = [(&raw const scales).addr(), (&raw const marks).addr()];
        assert_eq!(
            *HANDED.lock().unwrap(),
            [(
                [11, 12, 13, 1, 14, 15, addresses[0], addresses[1]],
                1.0,
                [64.0, 321.0, 96.0],
                [4.0, 0.25, 4.0],
            )]
        );
    }
}
