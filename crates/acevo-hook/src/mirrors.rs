//! How often the game draws the car's mirrors, at each known build's own
//! spot (BUILD-049). Once a frame it asks its planner how many of them get a
//! new picture, with a number of times a second that is the same from the
//! driver's seat and from far behind the car. Here a feature says a lower
//! one, knowing how far away they are.

use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use acevo_sys::game::{self, Mirrors, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// The game's planner, which answers how many are due after `seconds`, by
/// the slot's times a second.
type Plan = unsafe extern "system-unwind" fn(planner: usize, slot: usize, seconds: f32) -> i32;

/// What stands at the call in its place, with the mirrors behind the game's
/// own arguments.
type Planned =
    unsafe extern "system-unwind" fn(planner: usize, slot: usize, seconds: f32, all: usize) -> i32;

/// The most mirrors that are looked at. A car has five at most.
const MOST: usize = 16;

/// What the mod knows as the mirrors of a frame are planned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// How far the nearest mirror in use is from the camera, in metres, or
    /// nothing where there is none.
    pub distance: Option<f32>,
    /// How often a second the game has them drawn, for all together.
    pub rate: f32,
    /// Whether a test holds the game's own number against the feature's.
    pub rests: bool,
}

/// What a feature answers and hears, on the game's own thread, each at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// How often a second they are drawn. A number that is not below the
    /// game's changes nothing.
    pub rate: fn(&Look) -> f32,
    /// How many of them this frame draws.
    pub planned: fn(&Look, i32),
}

struct Installed {
    plan: Plan,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether a test asks for the game's own number.
static RESTS: AtomicBool = AtomicBool::new(false);

/// Why the mirrors are drawn as often as the game says.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how {0} plans its mirrors")]
    NotOnThisBuild(&'static str),
    #[error("the mirrors are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then asks `policy` in each frame that
/// has mirrors.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let mirrors = build
        .mirrors
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, mirrors)?;
    let plan = image
        .address(mirrors.plan.thunk)
        .ok_or(PatchError::OutOfReach)?;
    // SAFETY: the thunk goes to the planner whose bytes were checked above, which takes the planner, the slot and the seconds and answers a number.
    let plan = unsafe { std::mem::transmute::<usize, Plan>(plan) };
    if INSTALLED.set(Installed { plan, policy }).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Planned = on_plan;
    let code = stub(ours as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let call = mirrors
        .plan
        .run
        .checked_add(mirrors.plan.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, mirrors.plan.thunk, cave.address())?;
    Ok(())
}

fn check(image: Image, mirrors: &Mirrors) -> Result<(), PatchError> {
    image.check(&[
        (mirrors.plan.run, mirrors.plan.bytes),
        (mirrors.plan.thunk, &mirrors.thunk_bytes),
        (mirrors.planner, &mirrors.planner_bytes),
        (mirrors.slot, &mirrors.slot_bytes),
        (mirrors.eye, &mirrors.eye_bytes),
        (mirrors.list, &mirrors.list_bytes),
        (mirrors.step, &mirrors.step_bytes),
        (mirrors.in_use, &mirrors.in_use_bytes),
        (mirrors.view, &mirrors.view_bytes),
        (mirrors.place, &mirrors.place_bytes),
    ])
}

/// The game holds all of its mirrors in `rbx` at the call and hands the
/// planner three arguments, so they go into the fourth's place.
fn stub(ours: usize) -> Vec<u8> {
    // mov r9,rbx
    let mut code = vec![0x49, 0x89, 0xD9];
    code.extend(code::jump(ours));
    code
}

/// Has the game's own number stand, or the feature's again, for a test that
/// holds one against the other.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

/// The game plans the mirrors of a frame. It works the slot's number out
/// anew before each such call, or keeps one of its own there, so the slot
/// gets it back right after.
unsafe extern "system-unwind" fn on_plan(
    planner: usize,
    slot: usize,
    seconds: f32,
    all: usize,
) -> i32 {
    let Some(installed) = INSTALLED.get() else {
        return 1;
    };
    let rate = ptr::with_exposed_provenance_mut::<f32>(slot);
    // SAFETY: the planner is about to read the slot's number itself.
    let own = unsafe { rate.read() };
    let look = Look {
        // SAFETY: the game's own mirrors, which it just went over on this thread.
        distance: unsafe { nearest(all) },
        rate: own,
        rests: RESTS.load(Ordering::Relaxed),
    };
    let wanted = guard(own, || (installed.policy.rate)(&look));
    if wanted > 0.0 && wanted < own {
        // SAFETY: the game wrote this slot on this thread, and nobody else looks at it.
        unsafe { rate.write(wanted) };
    }
    // SAFETY: the game's own planner with the arguments the game passed.
    let drawn = unsafe { (installed.plan)(planner, slot, seconds) };
    // SAFETY: as above.
    unsafe { rate.write(own) };
    guard((), || (installed.policy.planned)(&look, drawn));
    drawn
}

/// How far the nearest mirror in use is from the camera. Each has a view of
/// its own, which stands where the mirror stood in the frame before.
///
/// # Safety
/// `all` is the game's own object with its mirrors, and no other thread
/// changes it.
unsafe fn nearest(all: usize) -> Option<f32> {
    // SAFETY: the game wrote the camera's place there earlier in this frame.
    let eye = unsafe { place(all.wrapping_add(layout::MIRRORS_EYE)) };
    let list = ptr::with_exposed_provenance::<[usize; 2]>(all.wrapping_add(layout::MIRRORS_LIST));
    // SAFETY: the start and the end of the list stand there, which the game just read.
    let [start, end] = unsafe { list.read() };
    let count = end.saturating_sub(start) / layout::MIRROR_LEN;
    let mut least: Option<f32> = None;
    for number in 0..count.min(MOST) {
        let mirror = start.wrapping_add(number.wrapping_mul(layout::MIRROR_LEN));
        let used = ptr::with_exposed_provenance::<u8>(mirror.wrapping_add(layout::MIRROR_IN_USE));
        // SAFETY: the byte lies within the mirror, which lies within the list.
        if unsafe { used.read() } == 0 {
            continue;
        }
        let view = ptr::with_exposed_provenance::<usize>(mirror.wrapping_add(layout::MIRROR_VIEW));
        // SAFETY: as above.
        let view = unsafe { view.read() };
        if view == 0 {
            continue;
        }
        // SAFETY: a mirror's view lives as long as the mirror, and the game moves it later in this frame on this thread.
        let own = unsafe { place(view.wrapping_add(layout::VIEW_PLACE)) };
        let distance = own
            .iter()
            .zip(eye)
            .map(|(own, eye)| (own - eye) * (own - eye))
            .sum::<f32>()
            .sqrt();
        // a place that is no number gives way to one that is
        least = Some(least.map_or(distance, |least| least.min(distance)));
    }
    least
}

/// # Safety
/// Three floats stand at `at`.
unsafe fn place(at: usize) -> [f32; 3] {
    // SAFETY: as the caller vouches.
    unsafe { ptr::with_exposed_provenance::<[f32; 3]>(at).read() }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A mirror and all of them, as far as the mod looks at them, in words.
    const MIRROR: usize = layout::MIRROR_LEN / 8;

    struct Laid {
        all: Vec<u64>,
        /// Kept since the others point into them.
        _mirrors: Vec<u64>,
        _views: Vec<Vec<f32>>,
    }

    /// The camera at `eye`, and mirrors by whether each is in use and where
    /// its view stands, where it has one.
    fn laid(eye: [f32; 3], mirrors: &[(bool, Option<[f32; 3]>)]) -> Laid {
        let mut words = vec![0_u64; MIRROR * mirrors.len() + 1];
        let mut views = Vec::new();
        for (number, (used, at)) in mirrors.iter().enumerate() {
            let own = &mut words[MIRROR * number..];
            own[layout::MIRROR_IN_USE / 8] = u64::from(*used);
            if let Some(at) = at {
                let mut view = vec![0.0; layout::VIEW_PLACE / 4 + 3];
                view[layout::VIEW_PLACE / 4..].copy_from_slice(at);
                own[layout::MIRROR_VIEW / 8] = view.as_ptr().expose_provenance() as u64;
                views.push(view);
            }
        }
        let start = words.as_ptr().expose_provenance() as u64;
        let mut all = vec![0_u64; layout::MIRRORS_EYE / 8 + 2];
        all[layout::MIRRORS_LIST / 8] = start;
        all[layout::MIRRORS_LIST / 8 + 1] = start + 8 * (MIRROR * mirrors.len()) as u64;
        let bits = eye.map(|number| u64::from(number.to_bits()));
        all[layout::MIRRORS_EYE / 8] = bits[0] | bits[1] << 32;
        all[layout::MIRRORS_EYE / 8 + 1] = bits[2];
        Laid {
            all,
            _mirrors: words,
            _views: views,
        }
    }

    impl Laid {
        fn at(&self) -> usize {
            self.all.as_ptr().expose_provenance()
        }

        fn nearest(&self) -> Option<f32> {
            // SAFETY: laid out as the game's own, and it outlives the call.
            unsafe { nearest(self.at()) }
        }
    }

    #[test]
    fn the_nearest_mirror_in_use_counts() {
        let eye = [10.0, 1.0, -5.0];
        let at = |x: f32| Some([10.0 + x, 1.0, -5.0]);
        let is = |mirrors: &[_]| laid(eye, mirrors).nearest();
        assert_eq!(is(&[]), None);
        assert_eq!(is(&[(true, None), (false, at(1.0))]), None);
        assert_eq!(is(&[(true, Some([13.0, 1.0, -1.0]))]), Some(5.0));
        assert_eq!(is(&[(true, Some([10.0, 7.0, 3.0]))]), Some(10.0));
        let three = [
            (true, at(6.0)),
            (false, at(1.0)),
            (true, at(-4.0)),
            (true, at(8.0)),
        ];
        assert_eq!(is(&three), Some(4.0));
        // a place that is no number is never taken for a near or a far one
        assert!(is(&[(true, at(f32::NAN))]).unwrap().is_nan());
        let strange = (true, at(f32::NAN));
        assert_eq!(is(&[strange, (true, at(6.0)), strange]), Some(6.0));
        // and no more are looked at than any car has
        let mut many = vec![(true, at(6.0)); MOST];
        many.push((true, at(1.0)));
        assert_eq!(is(&many), Some(6.0));
    }

    static ASKED: Mutex<Vec<(usize, u32, u32)>> = Mutex::new(Vec::new());
    static TOLD: Mutex<Vec<(Look, i32)>> = Mutex::new(Vec::new());

    /// The game's planner, which draws all whose number is at least 60.
    unsafe extern "system-unwind" fn plan(planner: usize, slot: usize, seconds: f32) -> i32 {
        // SAFETY: every slot of the test outlives the call.
        let rate = unsafe { ptr::with_exposed_provenance::<f32>(slot).read() };
        let row = (planner, rate.to_bits(), seconds.to_bits());
        ASKED.lock().unwrap().push(row);
        i32::from(rate >= 60.0)
    }

    #[test]
    fn far_mirrors_are_planned_by_the_feature_s_number_and_the_game_s_comes_back() {
        let installed = Installed {
            plan,
            policy: Policy {
                rate: |look| match look.distance {
                    _ if look.rests => look.rate,
                    None => panic!("the mod's own work failed"),
                    Some(far) if far > 90.0 => -1.0,
                    Some(far) if far > 50.0 => 600.0,
                    Some(far) if far > 3.0 => 20.0,
                    Some(_) => look.rate,
                },
                planned: |look, drawn| TOLD.lock().unwrap().push((*look, drawn)),
            },
        };
        assert!(INSTALLED.set(installed).is_ok());
        // called as the game does, with the mirrors in `rbx` and three arguments
        let ours: Planned = on_plan;
        let code = stub(ours as usize);
        assert_eq!(code[..3], [0x49, 0x89, 0xD9]);

        let mut slot = [60.0_f32, 1.0, 0.0, 0.25, 0.0];
        let at = slot.as_mut_ptr().expose_provenance();
        let ask = |mirrors: &[_]| {
            let laid = laid([0.0; 3], mirrors);
            // SAFETY: the slot and the mirrors are laid out as the game's own and outlive the call.
            let drawn = unsafe { on_plan(0x77, at, 0.125, laid.at()) };
            // SAFETY: the slot is the test's own.
            let kept = unsafe { ptr::with_exposed_provenance::<f32>(at).read() };
            assert!((kept - 60.0).abs() < f32::EPSILON);
            let [asked] = std::mem::take(&mut *ASKED.lock().unwrap())[..] else {
                panic!("the game's planner is asked once");
            };
            assert_eq!((asked.0, f32::from_bits(asked.2)), (0x77, 0.125));
            let [told] = std::mem::take(&mut *TOLD.lock().unwrap())[..] else {
                panic!("the feature hears of it once");
            };
            assert_eq!(told.1, drawn);
            (f32::from_bits(asked.1), drawn, told.0.distance)
        };
        let away = |x: f32| (true, Some([x, 0.0, 0.0]));
        assert_eq!(ask(&[away(1.0)]), (60.0, 1, Some(1.0)));
        assert_eq!(ask(&[away(5.0)]), (20.0, 0, Some(5.0)));
        // a number above the game's or below nothing changes nothing, as does a failure
        assert_eq!(ask(&[away(60.0)]), (60.0, 1, Some(60.0)));
        assert_eq!(ask(&[away(95.0)]), (60.0, 1, Some(95.0)));
        assert_eq!(ask(&[]), (60.0, 1, None));
        rest(true);
        assert_eq!(ask(&[away(5.0)]), (60.0, 1, Some(5.0)));
        rest(false);
        assert_eq!(ask(&[away(5.0)]), (20.0, 0, Some(5.0)));
    }

    #[test]
    fn an_exe_whose_mirrors_nobody_knows_is_left_alone() {
        let policy = Policy {
            rate: |look| look.rate,
            planned: |_, _| {},
        };
        assert!(matches!(
            install(policy),
            Err(InstallError::OtherBuild(_) | InstallError::NoStamp)
        ));
    }

    #[test]
    fn a_program_whose_bytes_differ_is_left_alone() {
        // the test's own program has none of the game's code
        let mirrors = game::V0_10_2.mirrors.as_ref().unwrap();
        assert!(matches!(
            check(Image::main().unwrap(), mirrors),
            Err(PatchError::BytesDiffer { rva }) if rva == mirrors.plan.run
        ));
    }
}
