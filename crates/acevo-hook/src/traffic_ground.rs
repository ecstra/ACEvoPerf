//! How the game sets its traffic on the ground, at each known build's own
//! spots. A car within 50 m of the camera stands on the last answer the game
//! has for it, and that may be from another road (BUG-028). Here a feature
//! says whether a car's answer counts. The game's own list is not touched.

use std::sync::OnceLock;

use acevo_sys::game::{self, CallSpot, TrafficGround};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use crate::process::read_words;

/// Goes over the traffic of a world, `seconds` after the last time.
type Pass = unsafe extern "system-unwind" fn(world: usize, going_on: usize, seconds: f32);

/// Where in the list the answer for the car's number at `number` would be.
type Place = unsafe extern "system-unwind" fn(number: usize) -> usize;

/// Finds or makes the answer for the car's number at `number`.
type Answer = unsafe extern "system-unwind" fn(list: usize, found: usize, number: usize) -> usize;

/// What a feature hears and answers, each at once. The look ups come on the
/// thread that draws, the answers on the physics' own, both under the game's
/// lock over its list.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The game goes over its traffic once more.
    pub pass: fn(),
    /// Whether the answer the game has for this car counts. Where it does
    /// not, the car stays at the height of its own way.
    pub counts: fn(car: u64) -> bool,
    /// The game has a new answer for this car.
    pub answered: fn(car: u64),
}

struct Installed {
    pass: Pass,
    place: Place,
    answer: Answer,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why the traffic is set on the ground as the game has it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how {0} sets its traffic on the ground")]
    NotOnThisBuild(&'static str),
    #[error("the traffic's ground is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` say whose answers
/// count.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let ground = build
        .traffic_ground
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, ground)?;
    let [remote, own] = &ground.passes;
    let address = |spot: &CallSpot| image.address(spot.thunk).ok_or(PatchError::OutOfReach);
    let (pass, place, answer) = (
        address(own)?,
        address(&ground.look)?,
        address(&ground.answer)?,
    );
    let installed = Installed {
        // SAFETY: both calls checked above hand the thunk the world, what goes on in it and the time alone, and read nothing it answers.
        pass: unsafe { std::mem::transmute::<usize, Pass>(pass) },
        // SAFETY: the function checked above takes the place of a number alone, and its call reads the answer out of `rax`.
        place: unsafe { std::mem::transmute::<usize, Place>(place) },
        // SAFETY: the call checked above hands the thunk these three places alone.
        answer: unsafe { std::mem::transmute::<usize, Answer>(answer) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let pass: Pass = on_pass;
    let place: Place = on_place;
    let answer: Answer = on_answer;
    for (spot, ours) in [
        (remote, pass as usize),
        (own, pass as usize),
        (&ground.answer, answer as usize),
        (&ground.look, place as usize),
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

fn check(image: Image, ground: &TrafficGround) -> Result<(), PatchError> {
    let [remote, own] = &ground.passes;
    image.check(&[
        (remote.run, remote.bytes),
        (own.run, own.bytes),
        (ground.near, &ground.near_bytes),
        (ground.look.run, ground.look.bytes),
        (ground.look.thunk, &ground.number_thunk_bytes),
        (ground.number, &ground.number_bytes),
        (ground.none, &ground.none_bytes),
        (ground.ask, &ground.ask_bytes),
        (ground.answer.run, ground.answer.bytes),
    ])
}

/// The game goes over its traffic.
unsafe extern "system-unwind" fn on_pass(world: usize, going_on: usize, seconds: f32) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    guard((), installed.policy.pass);
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.pass)(world, going_on, seconds) };
}

/// The game looks up the answer of a car within the 50 m.
unsafe extern "system-unwind" fn on_place(number: usize) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return 0;
    };
    // SAFETY: the game's own function with the argument the game passed.
    let place = unsafe { (installed.place)(number) };
    let counts = guard(true, || car(number).is_none_or(installed.policy.counts));
    // the game compares whole numbers at the place it is given, and this car's is never at the one beside its own
    if counts { place } else { place ^ 1 }
}

/// The physics has an answer for a car.
unsafe extern "system-unwind" fn on_answer(list: usize, found: usize, number: usize) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return found;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    let answer = unsafe { (installed.answer)(list, found, number) };
    guard((), || {
        if let Some(car) = car(number) {
            (installed.policy.answered)(car);
        }
    });
    answer
}

/// The number of a car, which the game keeps at `number`.
fn car(number: usize) -> Option<u64> {
    let [car] = read_words(number)?;
    Some(car)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// What the stand ins for the game's functions and the policy were told,
    /// in order.
    #[derive(Debug, PartialEq)]
    enum Told {
        Heard,
        Pass(usize, usize, f32),
        Asked(u64),
        Answer(usize, usize),
        Answered(u64),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    fn tell(told: Told) {
        TOLD.lock().unwrap().push(told);
    }

    fn told() -> Vec<Told> {
        std::mem::take(&mut *TOLD.lock().unwrap())
    }

    unsafe extern "system-unwind" fn pass(world: usize, going_on: usize, seconds: f32) {
        tell(Told::Pass(world, going_on, seconds));
    }

    /// The place of a car is a hundred times its number.
    unsafe extern "system-unwind" fn place(number: usize) -> usize {
        car(number).map_or(0, |car| usize::try_from(car).unwrap() * 100)
    }

    unsafe extern "system-unwind" fn answer(list: usize, found: usize, _number: usize) -> usize {
        tell(Told::Answer(list, found));
        found
    }

    /// The car the feature fails on.
    const FAILS: u64 = 13;

    /// Every even car's answer counts.
    const EVEN: Policy = Policy {
        pass: || tell(Told::Heard),
        counts: |car| {
            assert_ne!(car, FAILS, "the mod's own work failed");
            tell(Told::Asked(car));
            car.is_multiple_of(2)
        },
        answered: |car| tell(Told::Answered(car)),
    };

    fn at(car: &u64) -> usize {
        std::ptr::from_ref(car).addr()
    }

    #[test]
    fn the_game_s_calls_go_on_and_an_answer_that_does_not_count_is_not_found() {
        let installed = Installed {
            pass,
            place,
            answer,
            policy: EVEN,
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(install(EVEN), Err(InstallError::AlreadyInstalled)));

        // SAFETY: the stand in takes any arguments.
        unsafe { on_pass(1, 2, 0.5) };
        assert_eq!(told(), [Told::Heard, Told::Pass(1, 2, 0.5)]);

        // SAFETY: the stand in and the mod look at the number alone, here and below.
        assert_eq!(unsafe { on_place(at(&8)) }, 800);
        assert_eq!(told(), [Told::Asked(8)]);
        // the place beside it, whatever number of places the list has
        // SAFETY: as above.
        let beside = unsafe { on_place(at(&7)) };
        assert_eq!(told(), [Told::Asked(7)]);
        for places in [8, 64, 4_096] {
            assert_ne!(beside % places, 700 % places, "of {places}");
        }
        // the mod's own failure and a number that does not read leave the game its own
        // SAFETY: as above.
        assert_eq!(unsafe { on_place(at(&FAILS)) }, 1_300);
        // SAFETY: as above.
        assert_eq!(unsafe { on_place(0) }, 0);
        assert_eq!(told(), []);

        // SAFETY: as above.
        assert_eq!(unsafe { on_answer(5, 6, at(&7)) }, 6);
        assert_eq!(told(), [Told::Answer(5, 6), Told::Answered(7)]);
        // SAFETY: as above.
        assert_eq!(unsafe { on_answer(5, 6, 0) }, 6);
        assert_eq!(told(), [Told::Answer(5, 6)]);
    }

    #[test]
    fn a_program_whose_bytes_differ_is_left_alone() {
        // the test's own program has none of the game's code
        let ground = game::V0_10_2.traffic_ground.as_ref().unwrap();
        let [first, _] = &ground.passes;
        assert!(matches!(
            check(Image::main().unwrap(), ground),
            Err(PatchError::BytesDiffer { rva }) if rva == first.run
        ));
    }
}
