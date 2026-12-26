//! How often the game draws the car's mirrors, at each known build's own
//! spots (BUILD-049). Once a frame it goes over them and asks its planner
//! how many get a new picture, with a number of times a second that is the
//! same from the driver's seat and from far behind the car. Here a feature
//! says a lower one, knowing how far away they are.

use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use acevo_sys::game::{self, CallSpot, Mirrors, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// The game's going over all mirrors, which asks the planner in between.
type Round = unsafe extern "system-unwind" fn(all: usize, seconds: f32);

/// What stands at that call in its place, with the car's matrix and the view
/// the frame is drawn from behind the game's own arguments.
type Rounded = unsafe extern "system-unwind" fn(all: usize, seconds: f32, car: usize, view: usize);

/// The game's planner, which answers how many are due after `seconds`, by
/// the slot's times a second.
type Plan = unsafe extern "system-unwind" fn(planner: usize, slot: usize, seconds: f32) -> i32;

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
    round: Round,
    plan: Plan,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// The nearest mirror's distance while the game goes over them, by its bits,
/// and what stands there else, which is no number.
static NEAREST: AtomicU32 = AtomicU32::new(NONE);
const NONE: u32 = u32::MAX;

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
    let address = |spot: &CallSpot| image.address(spot.thunk).ok_or(PatchError::OutOfReach);
    let (round, plan) = (address(&mirrors.round)?, address(&mirrors.plan)?);
    let installed = Installed {
        // SAFETY: the call checked above hands the thunk all mirrors and the seconds, and reads nothing it answers.
        round: unsafe { std::mem::transmute::<usize, Round>(round) },
        // SAFETY: the thunk goes to the planner whose bytes were checked above, which takes the planner, the slot and the seconds and answers a number.
        plan: unsafe { std::mem::transmute::<usize, Plan>(plan) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (rounded, plan): (Rounded, Plan) = (on_round, on_plan);
    for (spot, code) in [
        (&mirrors.plan, code::jump(plan as usize).to_vec()),
        (&mirrors.round, stub(rounded as usize)),
    ] {
        let cave = Cave::reserve(image, code.len())?;
        cave.fill(&code)?;
        let call = spot
            .run
            .checked_add(spot.call_at)
            .ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, spot.thunk, cave.address())?;
    }
    Ok(())
}

fn check(image: Image, mirrors: &Mirrors) -> Result<(), PatchError> {
    image.check(&[
        (mirrors.round.run, mirrors.round.bytes),
        (mirrors.round.thunk, &mirrors.round_thunk_bytes),
        (mirrors.rounds, &mirrors.rounds_bytes),
        (mirrors.taking, &mirrors.taking_bytes),
        (mirrors.plan.run, mirrors.plan.bytes),
        (mirrors.plan.thunk, &mirrors.plan_thunk_bytes),
        (mirrors.planner, &mirrors.planner_bytes),
        (mirrors.slot, &mirrors.slot_bytes),
        (mirrors.view, &mirrors.view_bytes),
        (mirrors.place, &mirrors.place_bytes),
        (mirrors.shift, &mirrors.shift_bytes),
        (mirrors.list, &mirrors.list_bytes),
        (mirrors.step, &mirrors.step_bytes),
        (mirrors.in_use, &mirrors.in_use_bytes),
        (mirrors.on_car, &mirrors.on_car_bytes),
    ])
}

/// The game holds the car's matrix in `r15` and the view in `r13` at the
/// call and hands over two arguments, so they go into the next two's places.
fn stub(ours: usize) -> Vec<u8> {
    // mov r8,r15 and mov r9,r13
    let mut code = vec![0x4D, 0x89, 0xF8, 0x4D, 0x89, 0xE9];
    code.extend(code::jump(ours));
    code
}

/// Has the game's own number stand, or the feature's again, for a test that
/// holds one against the other.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

/// The game goes over all mirrors of a frame.
unsafe extern "system-unwind" fn on_round(all: usize, seconds: f32, car: usize, view: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the game's own mirrors, the car's matrix and the view it is about to go over them with, on the one thread that changes them.
    let nearest = unsafe { nearest(all, car, view) };
    NEAREST.store(nearest.map_or(NONE, f32::to_bits), Ordering::Relaxed);
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.round)(all, seconds) };
    NEAREST.store(NONE, Ordering::Relaxed);
}

/// The game plans the mirrors, within the going over them. It works the
/// slot's number out anew before each such call, or keeps one of its own
/// there, so the slot gets it back right after.
unsafe extern "system-unwind" fn on_plan(planner: usize, slot: usize, seconds: f32) -> i32 {
    let Some(installed) = INSTALLED.get() else {
        return 1;
    };
    let rate = ptr::with_exposed_provenance_mut::<f32>(slot);
    // SAFETY: the planner is about to read the slot's number itself.
    let own = unsafe { rate.read() };
    let distance = f32::from_bits(NEAREST.load(Ordering::Relaxed));
    let look = Look {
        distance: Some(distance).filter(|distance| !distance.is_nan()),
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

/// How far the nearest mirror in use is from the camera. Each has its place
/// on the car, and the car's matrix takes that into the world. The view a
/// mirror's own picture is drawn from is no help, since it stands off the
/// mirror, by 2.5 m where the car says nothing else.
///
/// # Safety
/// `all` is the game's own object with its mirrors, `car` the matrix of the
/// car they are on and `view` the one the frame is drawn from, or nothing,
/// and no other thread changes them.
unsafe fn nearest(all: usize, car: usize, view: usize) -> Option<f32> {
    if car == 0 || view == 0 {
        return None;
    }
    // SAFETY: the caller vouches for the matrix, sixteen floats in four rows.
    let car = unsafe { ptr::with_exposed_provenance::<[[f32; 4]; 4]>(car).read() };
    // SAFETY: the caller vouches for the view.
    let [x, y, z] = unsafe { place(view.wrapping_add(layout::VIEW_PLACE)) };
    // SAFETY: the shift lies within the game's object.
    let [on_x, on_y, on_z] = unsafe { place(all.wrapping_add(layout::MIRRORS_SHIFT)) };
    let eye = [x + on_x, y + on_y, z + on_z];
    let list = ptr::with_exposed_provenance::<[usize; 2]>(all.wrapping_add(layout::MIRRORS_LIST));
    // SAFETY: the start and the end of the list stand there, which the game goes over next.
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
        // SAFETY: as above.
        let on_car = unsafe { place(mirror.wrapping_add(layout::MIRROR_ON_CAR)) };
        let distance = away(car, on_car, eye);
        // a place that is no number gives way to one that is
        least = Some(least.map_or(distance, |least| least.min(distance)));
    }
    least
}

/// How far a place on the car is from the camera.
fn away([x, y, z, middle]: [[f32; 4]; 4], on_car: [f32; 3], eye: [f32; 3]) -> f32 {
    let [along_x, along_y, along_z] = on_car;
    let rows = x.iter().zip(y).zip(z).zip(middle);
    rows.zip(eye)
        .map(|((((x, y), z), middle), eye)| {
            // the camera goes off first, since both are thousands of metres from the world's middle
            let apart = (middle - eye) + along_x * x + along_y * y + along_z * z;
            apart * apart
        })
        .sum::<f32>()
        .sqrt()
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

    /// How long a mirror is, in floats.
    const MIRROR: usize = layout::MIRROR_LEN / 4;

    /// A car that is not turned, at the world's middle.
    const STRAIGHT: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    struct Laid {
        /// The object with all mirrors, whose list has to lie on a word.
        all: Vec<u64>,
        car: [[f32; 4]; 4],
        view: Vec<f32>,
        /// Kept since the list points into them.
        _mirrors: Vec<u64>,
    }

    /// The view at `eye`, and mirrors by whether each is in use and where on
    /// the car it is.
    fn laid(eye: [f32; 3], car: [[f32; 4]; 4], mirrors: &[(bool, [f32; 3])]) -> Laid {
        let mut words = vec![0_u64; layout::MIRROR_LEN / 8 * mirrors.len() + 1];
        for (number, (used, at)) in mirrors.iter().enumerate() {
            let mut float = |own: usize, bits: u32| {
                let at = MIRROR * number + own;
                words[at / 2] |= u64::from(bits) << (32 * (at % 2));
            };
            float(layout::MIRROR_IN_USE / 4, u32::from(*used));
            for (step, own) in at.iter().enumerate() {
                float(layout::MIRROR_ON_CAR / 4 + step, own.to_bits());
            }
        }
        let start = words.as_ptr().expose_provenance() as u64;
        let mut all = vec![0_u64; layout::MIRRORS_SHIFT / 8 + 2];
        all[layout::MIRRORS_LIST / 8] = start;
        all[layout::MIRRORS_LIST / 8 + 1] = start + (layout::MIRROR_LEN * mirrors.len()) as u64;
        let mut view = vec![0.0; layout::VIEW_PLACE / 4];
        view.extend(eye);
        Laid {
            all,
            car,
            view,
            _mirrors: words,
        }
    }

    impl Laid {
        /// With a shift on top of the view's place.
        fn shifted(mut self, shift: [f32; 3]) -> Laid {
            let bits = shift.map(|number| u64::from(number.to_bits()));
            self.all[layout::MIRRORS_SHIFT / 8] = bits[0] | bits[1] << 32;
            self.all[layout::MIRRORS_SHIFT / 8 + 1] = bits[2];
            self
        }

        fn view(&self) -> usize {
            self.view.as_ptr().expose_provenance()
        }

        fn at(&self) -> usize {
            self.all.as_ptr().expose_provenance()
        }

        fn car(&self) -> usize {
            self.car.as_ptr().expose_provenance()
        }

        fn nearest(&self) -> Option<f32> {
            // SAFETY: laid out as the game's own, and it outlives the call.
            unsafe { nearest(self.at(), self.car(), self.view()) }
        }
    }

    #[test]
    fn the_nearest_mirror_in_use_counts() {
        let is = |mirrors: &[_]| laid([0.0; 3], STRAIGHT, mirrors).nearest();
        assert_eq!(is(&[]), None);
        assert_eq!(is(&[(false, [1.0, 0.0, 0.0])]), None);
        assert_eq!(is(&[(true, [3.0, 0.0, 4.0])]), Some(5.0));
        assert_eq!(is(&[(true, [0.0, -6.0, 8.0])]), Some(10.0));
        let three = [
            (true, [6.0, 0.0, 0.0]),
            (false, [1.0, 0.0, 0.0]),
            (true, [-4.0, 0.0, 0.0]),
            (true, [8.0, 0.0, 0.0]),
        ];
        assert_eq!(is(&three), Some(4.0));
        // a place that is no number is never taken for a near or a far one
        let strange = (true, [f32::NAN, 0.0, 0.0]);
        assert!(is(&[strange]).unwrap().is_nan());
        assert_eq!(is(&[strange, (true, [6.0, 0.0, 0.0]), strange]), Some(6.0));
        // and no more are looked at than any car has
        let mut many = vec![(true, [6.0, 0.0, 0.0]); MOST];
        many.push((true, [1.0, 0.0, 0.0]));
        assert_eq!(is(&many), Some(6.0));
    }

    #[test]
    fn a_mirror_goes_with_its_car_through_the_world() {
        // the car stands far out and looks along the world's x, so its own z points there
        let car = [
            [0.0, 0.0, -1.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 0.0],
            [-3_488.0, 412.0, 3_808.0, 1.0],
        ];
        // the mirror is 0.75 m to the side, 1 m up and 1.25 m in front of its middle
        let mirror = [(true, [0.75, 1.0, 1.25])];
        let from = |eye| laid(eye, car, &mirror).nearest().unwrap();
        let is = |eye, wanted: f32| assert!((from(eye) - wanted).abs() < 0.001, "{eye:?}");
        // right at it, a metre above it, and 6 m behind the car's middle at its height
        is([-3_486.75, 413.0, 3_807.25], 0.0);
        is([-3_486.75, 414.0, 3_807.25], 1.0);
        is([-3_494.0, 413.0, 3_807.25], 7.25);
        // were it turned the other way round it would stand elsewhere
        assert!(from([-3_489.25, 413.0, 3_808.75]) > 2.5);
        // the camera stands where its view does with the game's shift on top
        let behind = laid([-3_494.0, 413.0, 3_807.25], car, &mirror);
        let shifted = behind.shifted([7.25, 3.0, 4.0]).nearest().unwrap();
        assert!((shifted - 5.0).abs() < 0.001, "{shifted}");
    }

    #[test]
    fn without_a_car_or_a_view_nothing_is_known() {
        let laid = laid([0.0; 3], STRAIGHT, &[(true, [6.0, 0.0, 0.0])]);
        for (car, view, wanted) in [
            (laid.car(), laid.view(), Some(6.0)),
            (0, laid.view(), None),
            (laid.car(), 0, None),
        ] {
            // SAFETY: laid out as the game's own, and it outlives the call.
            assert_eq!(unsafe { nearest(laid.at(), car, view) }, wanted);
        }
    }

    static ASKED: Mutex<Vec<(usize, u32, u32)>> = Mutex::new(Vec::new());
    static TOLD: Mutex<Vec<(Look, i32)>> = Mutex::new(Vec::new());
    static SLOT: Mutex<[f32; 5]> = Mutex::new([60.0, 1.0, 0.0, 0.25, 0.0]);

    /// The game's going over the mirrors, which plans them in between.
    unsafe extern "system-unwind" fn round(_all: usize, seconds: f32) {
        let slot = SLOT.lock().unwrap().as_mut_ptr().expose_provenance();
        // SAFETY: the slot is laid out as the game's and lives as long as the test.
        unsafe { on_plan(0x77, slot, seconds) };
    }

    /// The game's planner, which draws where the number is at least 60.
    unsafe extern "system-unwind" fn plan(planner: usize, slot: usize, seconds: f32) -> i32 {
        // SAFETY: as above.
        let rate = unsafe { ptr::with_exposed_provenance::<f32>(slot).read() };
        let row = (planner, rate.to_bits(), seconds.to_bits());
        ASKED.lock().unwrap().push(row);
        i32::from(rate >= 60.0)
    }

    #[test]
    fn far_mirrors_are_planned_by_the_feature_s_number_and_the_game_s_comes_back() {
        let installed = Installed {
            round,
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
        let ours: Rounded = on_round;
        assert_eq!(
            stub(ours as usize)[..6],
            [0x4D, 0x89, 0xF8, 0x4D, 0x89, 0xE9]
        );

        let ask = |mirrors: &[_]| {
            let laid = laid([0.0; 3], STRAIGHT, mirrors);
            // SAFETY: the mirrors, the car and the view are laid out as the game's own and outlive the call.
            unsafe { on_round(laid.at(), 0.125, laid.car(), laid.view()) };
            // nothing is known of the distance outside of it
            assert_eq!(NEAREST.load(Ordering::Relaxed), NONE);
            assert!((SLOT.lock().unwrap()[0] - 60.0).abs() < f32::EPSILON);
            let [asked] = std::mem::take(&mut *ASKED.lock().unwrap())[..] else {
                panic!("the game's planner is asked once");
            };
            assert_eq!((asked.0, f32::from_bits(asked.2)), (0x77, 0.125));
            let [told] = std::mem::take(&mut *TOLD.lock().unwrap())[..] else {
                panic!("the feature hears of it once");
            };
            (f32::from_bits(asked.1), told.1, told.0.distance)
        };
        let at = |x: f32| (true, [x, 0.0, 0.0]);
        assert_eq!(ask(&[at(1.0)]), (60.0, 1, Some(1.0)));
        assert_eq!(ask(&[at(5.0)]), (20.0, 0, Some(5.0)));
        // a number above the game's or below nothing changes nothing, as does a failure
        assert_eq!(ask(&[at(60.0)]), (60.0, 1, Some(60.0)));
        assert_eq!(ask(&[at(95.0)]), (60.0, 1, Some(95.0)));
        assert_eq!(ask(&[]), (60.0, 1, None));
        assert_eq!(ask(&[at(f32::NAN)]), (60.0, 1, None));
        rest(true);
        assert_eq!(ask(&[at(5.0)]), (60.0, 1, Some(5.0)));
        rest(false);
        assert_eq!(ask(&[at(5.0)]), (20.0, 0, Some(5.0)));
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
            Err(PatchError::BytesDiffer { rva }) if rva == mirrors.round.run
        ));
    }
}
