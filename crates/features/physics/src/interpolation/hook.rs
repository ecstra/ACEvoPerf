//! The moment a frame shows, at each known build's own spots. The game reads
//! its clock at the top of a frame, waits for the card, and takes the
//! physics' cars after that as the last whole step left them. Here a feature
//! hears the clock after the wait, may say anew how long the frame took, and
//! may move the frame's own copy of each car. A server's traffic is copied
//! right behind the cars, from the same step, and goes along with them.

#![expect(
    unsafe_code,
    reason = "the hook this fix has in the game, and the functions of the game behind it"
)]

mod car;
mod traffic;

use std::cell::Cell;
use std::ptr;
use std::sync::OnceLock;

use engine::guard::guard;
use engine::patch::{Cave, Image, PatchError, code};
use engine::process::{read_counts, read_memory, read_words};
use game::{Unknown, running};

use super::places::{self, Places};
use crate::shared::{PHYSICS_MAY_PAUSE, PHYSICS_PAUSED, PHYSICS_STEP_END};

pub use car::Car;

/// Reads the game's clock, in milliseconds.
type Clock = unsafe extern "system-unwind" fn() -> f64;

/// Copies the controller's cars into a list, their time into a place of its
/// own, and twelve more things the mod does not look at.
type Copy = unsafe extern "system-unwind" fn(
    controller: usize,
    cars: usize,
    time: usize,
    more: usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> usize;

/// Copies so many cars of a server's traffic into a list.
type CopyTraffic = unsafe extern "system-unwind" fn(list: usize, first: usize, count: usize);

/// A frame as its wait is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The game's clock, in milliseconds.
    pub now: f64,
    /// How long the frame before took, in seconds, as the game has it.
    pub took: f32,
    /// Whether the game evens that time out over several frames.
    pub evened: bool,
}

/// The step of the physics the cars of a frame are from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// When it ends, on the clock of `Frame::now`.
    pub end: f64,
    /// How long it is, in milliseconds of the physics' own time.
    pub length: f32,
    /// How much of that time goes by in as much of the clock's.
    pub rate: f64,
    /// The physics' own time at that end. It goes on by a step each time,
    /// where the end also leaps over what the physics could not make.
    pub own: f64,
    /// Whether the physics is paused, so no step follows this one.
    pub paused: bool,
}

/// What a feature answers, on the thread that draws the game's frames, so it
/// answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// How long the frame before took, in seconds, or none to leave it.
    pub frame: fn(Frame) -> Option<f32>,
    /// How far the cars of this step are moved, in seconds of the physics'
    /// time, or none to leave them.
    pub step: fn(Step) -> Option<f64>,
    /// The car moved by so many seconds, or none to leave it.
    pub car: fn(&Car, f64) -> Option<Car>,
}

struct Installed {
    clock: Clock,
    copy: Copy,
    traffic: CopyTraffic,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

thread_local! {
    /// How far the cars of the frame under way were moved, in seconds, kept
    /// for the traffic by the one thread that draws.
    static MOVED: Cell<f64> = const { Cell::new(0.0) };
}

/// Why a frame shows what the game has it show.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} takes its cars")]
    NotOnThisBuild(&'static str),
    #[error("the frames' moments are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` say what each frame
/// shows.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (image, version) = running()?;
    let moment = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    check(image, moment)?;
    let (clock, copy) = (image.at(moment.waited.thunk)?, image.at(moment.copy.thunk)?);
    let traffic = image.at(moment.traffic.thunk)?;
    let installed = Installed {
        // SAFETY: the thunk goes to the game's clock, whose bytes checked above take nothing, and its call takes the answer out of `xmm0`.
        clock: unsafe { std::mem::transmute::<usize, Clock>(clock) },
        // SAFETY: the call checked above hands the thunk these places alone, four in registers and eleven on the stack.
        copy: unsafe { std::mem::transmute::<usize, Copy>(copy) },
        // SAFETY: the call checked above hands the thunk a list, the first car and how many there are, and reads nothing it answers.
        traffic: unsafe { std::mem::transmute::<usize, CopyTraffic>(traffic) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let waited: Waited = on_waited;
    let copy: Copy = on_copy;
    let traffic: CopyTraffic = on_traffic;
    moment.traffic.go_to_ours(image, traffic as usize)?;
    moment.copy.go_to_ours(image, copy as usize)?;
    let cave = Cave::with(image, &with_the_loop(waited as usize))?;
    moment.waited.go_to(image, cave.address())?;
    Ok(())
}

fn check(image: Image, moment: &Places) -> Result<(), PatchError> {
    let car = &moment.car;
    image.check(&[
        moment.waited.place(),
        (moment.waited.thunk, &moment.clock_thunk_bytes),
        (moment.clock, &moment.clock_bytes),
        (moment.took, &moment.took_bytes),
        (moment.own, &moment.own_bytes),
        (moment.same, &moment.same_bytes),
        (moment.evened, &moment.evened_bytes),
        moment.copy.place(),
        moment.traffic.place(),
        (moment.traffic.thunk, &moment.traffic_thunk_bytes),
        (moment.rate, &moment.rate_bytes),
        (moment.passes, &moment.passes_bytes),
        (moment.length, &moment.length_bytes),
        (moment.paused, &moment.paused_bytes),
        (car.body, &car.body_bytes),
        (car.speed, &car.speed_bytes),
        (car.place, &car.place_bytes),
        (car.turning, &car.turning_bytes),
        (car.wheels, &car.wheels_bytes),
        (car.wheel, &car.wheel_bytes),
        (car.hub, &car.hub_bytes),
        (car.next, &car.next_bytes),
        (car.ground, &car.ground_bytes),
        (car.ground_x, &car.ground_x_bytes),
    ])
}

/// What the cave calls in place of the game's clock, with the frame loop's
/// stack and the object the loop belongs to.
type Waited = unsafe extern "system-unwind" fn(stack: usize, of_loop: usize) -> f64;

/// A jump to `target` that hands it the caller's stack pointer and `r14`,
/// `lea rcx,[rsp+8]`, `mov rdx,r14`. It takes no stack of its own, so a walk
/// passes it without unwind data.
fn with_the_loop(target: usize) -> Vec<u8> {
    let mut code = vec![0x48, 0x8D, 0x4C, 0x24, 0x08, 0x4C, 0x89, 0xF2];
    code.extend(code::jump(target));
    code
}

/// The wait of a frame is over, and the game reads its clock.
unsafe extern "system-unwind" fn on_waited(stack: usize, of_loop: usize) -> f64 {
    let Some(installed) = INSTALLED.get() else {
        return 0.0;
    };
    // SAFETY: the game's own function, which takes nothing.
    let now = unsafe { (installed.clock)() };
    guard((), || {
        say_anew(installed.policy, stack, of_loop, now);
    });
    now
}

/// Asks how long the frame before took and writes the answer wherever the
/// loop has it. Nothing where that does not read.
fn say_anew(policy: Policy, stack: usize, of_loop: usize, now: f64) -> Option<()> {
    let times = stack.checked_add(places::LOOP_TOOK)?;
    let clock = of_loop.checked_add(places::LOOP_CLOCK)?;
    let [took, world, own] = read_counts(times)?.map(f32::from_bits);
    let mut evened = [0];
    if !read_memory(clock.checked_add(places::FRAME_CLOCK_EVENED)?, &mut evened) {
        return None;
    }
    let said = (policy.frame)(Frame {
        now,
        took,
        evened: evened != [0],
    })?;
    let more = said / took;
    if !more.is_finite() {
        return None;
    }
    let took = clock.checked_add(places::FRAME_CLOCK_TOOK)?;
    let times = ptr::with_exposed_provenance_mut::<[f32; 3]>(times);
    // Windows' own way of writing to a process looks through the whole block of memory a place lies in, which takes up to milliseconds
    // SAFETY: the three times lie on the stack of the loop that waits for this call, were read right above, and are the game's to write once a frame, on this very thread.
    unsafe { times.write_unaligned([said, world * more, own * more]) };
    // SAFETY: the clock belongs to the loop, was read right above, and is written on this very thread alone.
    unsafe { ptr::with_exposed_provenance_mut::<f32>(took).write_unaligned(said) };
    Some(())
}

/// A frame gets its cars. The game copies them first, and holds the lock
/// over them until this is done.
unsafe extern "system-unwind" fn on_copy(
    controller: usize,
    cars: usize,
    time: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
    a8: usize,
    a9: usize,
    a10: usize,
    a11: usize,
    a12: usize,
    a13: usize,
    a14: usize,
    a15: usize,
) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return 0;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    let answer = unsafe {
        (installed.copy)(
            controller, cars, time, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15,
        )
    };
    // where the cars stay, the traffic does too
    MOVED.set(0.0);
    guard((), || {
        move_cars(installed.policy, controller, cars);
    });
    answer
}

/// The same frame gets a server's traffic, under the same lock.
unsafe extern "system-unwind" fn on_traffic(list: usize, first: usize, count: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.traffic)(list, first, count) };
    guard((), || {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a few hundredths of a second, which need no more than an f32 holds"
        )]
        let seconds = MOVED.get() as f32;
        // SAFETY: the game has just copied the cars into this list, which is the frame's own until this returns.
        unsafe { traffic::move_all(list, seconds) };
    });
}

/// Moves each car of the list at `list`, which the controller's step left.
/// Nothing where that does not read.
fn move_cars(policy: Policy, controller: usize, list: usize) -> Option<()> {
    let time = |at: usize| {
        let [bits] = read_words(controller.checked_add(at)?)?;
        Some(f64::from_bits(bits))
    };
    let marked = |at: usize| {
        let mut mark = [0];
        read_memory(controller.checked_add(at)?, &mut mark).then_some(mark != [0])
    };
    let [length] = read_counts(controller.checked_add(places::PHYSICS_STEP_LENGTH)?)?;
    let length = f32::from_bits(length);
    let end = time(places::PHYSICS_CARS_TIME)?;
    // both times are a step on already while the next one is under way
    let under_way = time(PHYSICS_STEP_END)? > end;
    let next = if under_way { f64::from(length) } else { 0.0 };
    let step = Step {
        end,
        own: time(places::PHYSICS_TIME)? - next,
        length,
        rate: time(places::PHYSICS_RATE)?,
        // as the game itself asks
        paused: marked(PHYSICS_MAY_PAUSE)? && marked(PHYSICS_PAUSED)?,
    };
    let cars = car::cars(list)?;
    let seconds = (policy.step)(step)?;
    MOVED.set(seconds);
    for at in cars {
        // SAFETY: the game has just copied its cars to this list, whose start and end were read right above, and nobody else has the frame's own copy before this returns.
        let Some(laid) = (unsafe { car::laid(at) }) else {
            continue;
        };
        if let Some(moved) = (policy.car)(&car::read(laid), seconds) {
            car::write(laid, &moved);
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use base::game_build::Version;

    use super::*;

    /// The loop's three times, right where it has them.
    #[repr(C)]
    struct Stack {
        before: [f32; places::LOOP_TOOK / 4],
        took: [f32; 3],
        behind: f32,
    }

    /// The object the loop belongs to, up to the end of its clock.
    fn loop_with(took: f32, evened: u8) -> Vec<u8> {
        let mut of_loop = vec![0; places::LOOP_CLOCK + 0x60];
        let at = places::LOOP_CLOCK + places::FRAME_CLOCK_TOOK;
        of_loop[at..at + 4].copy_from_slice(&took.to_le_bytes());
        of_loop[places::LOOP_CLOCK + places::FRAME_CLOCK_EVENED] = evened;
        of_loop
    }

    fn stack(took: [f32; 3]) -> Stack {
        Stack {
            before: [7.0; places::LOOP_TOOK / 4],
            took,
            behind: 7.0,
        }
    }

    static HEARD: Mutex<Vec<Frame>> = Mutex::new(Vec::new());

    /// A policy that has each frame take half as long, a step move its cars
    /// by its own end, and a car stand where that says.
    const HALF: Policy = Policy {
        frame: |frame| {
            HEARD.lock().unwrap().push(frame);
            (!frame.evened).then_some(frame.took / 2.0)
        },
        step: |step| (step.rate > 0.0).then_some(step.end + f64::from(step.length)),
        car: |car, seconds| {
            #[expect(clippy::cast_possible_truncation, reason = "a small whole number")]
            let place = [seconds as f32; 3];
            (car.speed[0] > 0.0).then_some(Car {
                places: [place; 5],
                ..*car
            })
        },
    };

    #[test]
    fn a_time_said_anew_reaches_all_three_and_the_clock_itself() {
        let (mut own, mut of_loop) = (stack([0.016, 0.008, 0.032]), loop_with(0.016, 0));
        let said = say_anew(
            HALF,
            (&raw mut own).expose_provenance(),
            of_loop.as_mut_ptr().expose_provenance(),
            500.0,
        );
        assert_eq!(said, Some(()));
        assert_eq!(own.took, [0.008, 0.004, 0.016]);
        assert_eq!((own.before, own.behind), ([7.0; 22], 7.0));
        assert_eq!(of_loop, loop_with(0.008, 0));
        let heard = Frame {
            now: 500.0,
            took: 0.016,
            evened: false,
        };
        assert!(HEARD.lock().unwrap().contains(&heard));
    }

    #[test]
    fn a_time_the_policy_leaves_and_one_of_nothing_stay() {
        // one the game evens out, one of no length and one that is no number
        for (took, evened) in [(0.016, 1), (0.0, 0), (f32::NAN, 0)] {
            let (own, of_loop) = (stack([took, 0.008, 0.032]), loop_with(took, evened));
            let said = say_anew(HALF, (&raw const own).addr(), of_loop.as_ptr().addr(), 1.0);
            assert_eq!(said, None);
            assert_eq!(own.took[1..], [0.008, 0.032]);
            assert_eq!(of_loop, loop_with(took, evened));
        }
        assert_eq!(say_anew(HALF, 0, 0, 1.0), None);
    }

    /// A controller whose cars' step ends at 40 and is 3 long.
    fn controller(rate: f64) -> Vec<u8> {
        let mut controller = vec![0; PHYSICS_PAUSED + 1];
        for (at, time) in [
            (places::PHYSICS_CARS_TIME, 40.0),
            (PHYSICS_STEP_END, 40.0),
            (places::PHYSICS_TIME, 9.0),
            (places::PHYSICS_RATE, rate),
        ] {
            controller[at..at + 8].copy_from_slice(&f64::to_le_bytes(time));
        }
        let at = places::PHYSICS_STEP_LENGTH;
        controller[at..at + 4].copy_from_slice(&3.0_f32.to_le_bytes());
        controller
    }

    /// Two cars, of which the second alone drives.
    fn two_cars() -> Vec<u8> {
        let mut cars = vec![0; 2 * places::CAR_BYTES];
        let at = places::CAR_BYTES + places::CAR_SPEED;
        cars[at..at + 4].copy_from_slice(&5.0_f32.to_le_bytes());
        cars
    }

    fn list(cars: &mut [u8]) -> [usize; 2] {
        let start = cars.as_mut_ptr().expose_provenance();
        [start, start + cars.len()]
    }

    #[test]
    fn each_car_the_policy_moves_is_written_and_no_other() {
        let (mut cars, controller) = (two_cars(), controller(1.0));
        let list = list(&mut cars);
        let moved = move_cars(HALF, controller.as_ptr().addr(), list.as_ptr().addr());
        assert_eq!(moved, Some(()));
        let mut expected = two_cars();
        for at in [
            places::CAR_PLACE,
            places::CAR_GROUND,
            places::CAR_GROUND + 12,
            places::CAR_GROUND + 24,
            places::CAR_GROUND + 36,
        ] {
            for more in [0, 4, 8] {
                let at = places::CAR_BYTES + at + more;
                expected[at..at + 4].copy_from_slice(&43.0_f32.to_le_bytes());
            }
        }
        assert_eq!(cars, expected);
    }

    #[test]
    fn a_step_the_policy_leaves_and_a_list_that_is_none_move_nothing() {
        let (mut cars, still, going) = (two_cars(), controller(0.0), controller(1.0));
        let list = list(&mut cars);
        for (controller, list) in [
            (still.as_ptr().addr(), list.as_ptr().addr()),
            (0, list.as_ptr().addr()),
            (going.as_ptr().addr(), 0),
        ] {
            assert_eq!(move_cars(HALF, controller, list), None);
        }
        assert_eq!(cars, two_cars());
    }

    #[test]
    fn a_step_says_whether_the_physics_is_paused() {
        static STEPS: Mutex<Vec<Step>> = Mutex::new(Vec::new());
        let policy = Policy {
            step: |step| {
                STEPS.lock().unwrap().push(step);
                None
            },
            ..HALF
        };
        let mut cars = two_cars();
        let list = list(&mut cars);
        // a server's physics may not be paused, whatever its mark says
        for (may, is, paused) in [
            (0, 0, false),
            (0, 1, false),
            (1, 0, false),
            (1, 1, true),
            (255, 2, true),
        ] {
            let mut controller = controller(1.0);
            controller[PHYSICS_MAY_PAUSE] = may;
            controller[PHYSICS_PAUSED] = is;
            move_cars(policy, controller.as_ptr().addr(), list.as_ptr().addr());
            let step = Step {
                end: 40.0,
                length: 3.0,
                rate: 1.0,
                own: 9.0,
                paused,
            };
            assert_eq!(STEPS.lock().unwrap().pop(), Some(step), "{may} {is}");
        }
    }

    #[test]
    fn a_step_says_the_physics_own_time_its_cars_are_from() {
        static OWN: Mutex<Vec<f64>> = Mutex::new(Vec::new());
        let policy = Policy {
            step: |step| {
                OWN.lock().unwrap().push(step.own);
                None
            },
            ..HALF
        };
        let mut cars = two_cars();
        let list = list(&mut cars);
        // the cars' step is the last, the next is under way, and so after a skip of 50
        for (end, own) in [(40.0, 9.0), (43.0, 6.0), (93.0, 6.0)] {
            let mut controller = controller(1.0);
            let at = PHYSICS_STEP_END;
            controller[at..at + 8].copy_from_slice(&f64::to_le_bytes(end));
            move_cars(policy, controller.as_ptr().addr(), list.as_ptr().addr());
            assert_eq!(OWN.lock().unwrap().pop(), Some(own), "{end}");
        }
    }

    #[test]
    fn a_program_whose_bytes_differ_is_left_alone() {
        // the test's own program has none of the game's code
        let image = Image::main().unwrap();
        let moment = Places::of(Version::V0_10_2).unwrap();
        let first = moment.waited.run;
        assert!(matches!(
            check(image, moment),
            Err(PatchError::BytesDiffer { rva }) if rva == first
        ));
    }

    #[test]
    fn the_jump_hands_on_the_caller_s_stack() {
        static STACK: Mutex<usize> = Mutex::new(0);
        unsafe extern "system-unwind" fn target(stack: usize, _of_loop: usize) -> f64 {
            *STACK.lock().unwrap() = stack;
            1.5
        }
        let ours: Waited = target;
        let code = with_the_loop(ours as usize);
        assert_eq!(code[..8], [0x48, 0x8D, 0x4C, 0x24, 0x08, 0x4C, 0x89, 0xF2]);
        let cave = Cave::reserve(Image::main().unwrap(), code.len()).unwrap();
        cave.fill(&code).unwrap();
        // SAFETY: the cave jumps to the function above, which takes any two numbers, and lives as long as the process.
        let through = unsafe { std::mem::transmute::<usize, Clock>(cave.address()) };
        let here = 0_u8;
        // SAFETY: as above.
        assert_eq!(unsafe { through() }, 1.5);
        let stack = *STACK.lock().unwrap();
        // the caller's stack pointer at the call, below what the caller keeps on its stack
        assert_eq!(stack % 16, 0);
        assert!(stack.abs_diff((&raw const here).addr()) < 0x1_0000);
    }

    #[test]
    fn the_game_s_calls_go_on_with_all_they_were_given() {
        static GIVEN: Mutex<Vec<usize>> = Mutex::new(Vec::new());
        unsafe extern "system-unwind" fn clock() -> f64 {
            812.25
        }
        unsafe extern "system-unwind" fn copy(
            controller: usize,
            cars: usize,
            time: usize,
            a4: usize,
            a5: usize,
            a6: usize,
            a7: usize,
            a8: usize,
            a9: usize,
            a10: usize,
            a11: usize,
            a12: usize,
            a13: usize,
            a14: usize,
            a15: usize,
        ) -> usize {
            *GIVEN.lock().unwrap() = vec![
                controller, cars, time, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15,
            ];
            77
        }
        unsafe extern "system-unwind" fn copy_traffic(list: usize, first: usize, count: usize) {
            GIVEN.lock().unwrap().extend([list, first, count]);
        }
        let installed = Installed {
            clock,
            copy,
            traffic: copy_traffic,
            policy: HALF,
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(install(HALF), Err(InstallError::AlreadyInstalled)));

        let (mut own, mut of_loop) = (stack([0.016, 0.016, 0.016]), loop_with(0.016, 0));
        let (at, clock) = (
            (&raw mut own).expose_provenance(),
            of_loop.as_mut_ptr().expose_provenance(),
        );
        // SAFETY: the stand in takes nothing, and the mod looks at the two above.
        let now = unsafe { on_waited(at, clock) };
        assert_eq!(now, 812.25);
        assert_eq!(own.took, [0.008; 3]);

        let (mut cars, controller) = (two_cars(), controller(1.0));
        let list = list(&mut cars);
        let (controller, list) = (controller.as_ptr().addr(), list.as_ptr().addr());
        // SAFETY: the stand in takes any numbers, and the mod looks at the controller and the list above.
        let answer = unsafe {
            on_copy(
                controller, list, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
            )
        };
        assert_eq!(answer, 77);
        assert_eq!(GIVEN.lock().unwrap()[..2], [controller, list]);
        assert_eq!(GIVEN.lock().unwrap()[2..], Vec::from_iter(3..=15));
        assert_ne!(cars, two_cars());

        // the traffic behind them goes on for as long, 43 s by this policy, and stays where the cars do
        let still = self::controller(0.0);
        for (controller, place) in [(controller, 1.0 + 43.0 * 2.0), (still.as_ptr().addr(), 1.0)] {
            let numbers = [
                1.0_f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            ];
            let mut traffic = numbers.map(f32::to_le_bytes);
            let traffic_list = self::list(traffic.as_flattened_mut());
            let at = traffic_list.as_ptr().addr();
            // SAFETY: as above, and the traffic is the test's own.
            unsafe {
                on_copy(
                    controller, list, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
                )
            };
            // SAFETY: as above.
            unsafe { on_traffic(at, 5, 1) };
            assert_eq!(GIVEN.lock().unwrap()[15..], [at, 5, 1]);
            assert_eq!(f32::from_le_bytes(traffic[0]), place);
        }
    }
}
