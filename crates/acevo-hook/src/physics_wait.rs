//! How the physics' thread waits for its next step, at each known build's
//! own spots (BUILD-047). The game goes round in a loop that only reads the
//! clock until the step is due, which takes a whole core. Here the thread
//! sleeps for the part of that time a policy says, and the loop does the
//! rest.
//!
//! The one entry point that blocks. It never does for longer than the game
//! would have gone round, and only on the physics' own thread.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use acevo_sys::game::{self, layout};

use crate::fine_timer::FineTimer;
use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// The game's clock, in milliseconds.
type Clock = unsafe extern "system-unwind" fn() -> f64;

/// `mov rcx,rsi`, which hands the mod the controller. The game's call passes
/// nothing, and the loop keeps the controller in `rsi`.
const WITH_CONTROLLER: [u8; 3] = [0x48, 0x89, 0xF1];

/// What the thread is told and asked, on that thread alone.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The next step is due in so many milliseconds. Answers how many to
    /// sleep, or nothing.
    pub waits: fn(left: f64) -> Option<f64>,
    /// A sleep ended.
    pub slept: fn(Slept),
    /// A step starts, so many milliseconds behind its time.
    pub starts: fn(late: f64),
}

/// A sleep of the thread's, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slept {
    pub asked: f64,
    pub took: f64,
    /// How long before the step was due it ended, below 0 where it was
    /// behind it.
    pub left: f64,
}

struct Installed {
    clock: Clock,
    timer: FineTimer,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether the game's own way is asked for.
static RESTS: AtomicBool = AtomicBool::new(false);

/// Why the physics waits as the game has it.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how the physics waits in {0}")]
    NotOnThisBuild(&'static str),
    #[error("Windows has no fine timer here")]
    NoTimer,
    #[error("the physics' waiting is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has the physics sleep as `policy`
/// says.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let rest = build
        .physics_rest
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    image.check(&[
        (rest.ask.run, rest.ask.bytes),
        (rest.ask.thunk, &rest.clock_thunk_bytes),
        (rest.clock, &rest.clock_bytes),
        (rest.over, &rest.over_bytes),
    ])?;
    let clock = image
        .address(rest.ask.thunk)
        .ok_or(PatchError::OutOfReach)?;
    let installed = Installed {
        // SAFETY: the thunk goes to the clock, whose bytes were checked above, which takes nothing and answers in `xmm0`.
        clock: unsafe { std::mem::transmute::<usize, Clock>(clock) },
        timer: FineTimer::new().ok_or(InstallError::NoTimer)?,
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: unsafe extern "system-unwind" fn(usize) -> f64 = on_ask;
    let mut code = WITH_CONTROLLER.to_vec();
    code.extend(code::jump(ours as usize));
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let call = rest.ask.run.checked_add(rest.ask.call_at);
    let call = call.ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, rest.ask.thunk, cave.address())?;
    Ok(())
}

/// Asks for the game's own way, or for the sleep again, for a test that
/// holds one against the other.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

/// The loop reads the clock, at its top. Whatever this answers is the time
/// the game goes on with.
unsafe extern "system-unwind" fn on_ask(controller: usize) -> f64 {
    let Some(installed) = INSTALLED.get() else {
        return 0.0;
    };
    // SAFETY: the game's own clock, as the game calls it.
    let read = || unsafe { (installed.clock)() };
    let now = read();
    // SAFETY: the loop keeps the live controller in the register the cave hands on.
    let (due, stands) = unsafe { look(controller) };
    let left = due - now;
    // the physics is over or paused, where the game sleeps by itself, or its time is none
    if stands || left.is_nan() {
        return now;
    }
    if left < 0.0 {
        guard((), || (installed.policy.starts)(-left));
        return now;
    }
    if RESTS.load(Ordering::Relaxed) {
        return now;
    }
    let asked = guard(None, || (installed.policy.waits)(left));
    // a policy that asks for more than there is would make the step late
    let Some(asked) = asked.filter(|asked| *asked > 0.0 && *asked <= left) else {
        std::hint::spin_loop();
        return now;
    };
    if !installed.timer.sleep(asked) {
        return now;
    }
    let woke = read();
    let slept = Slept {
        asked,
        took: woke - now,
        left: due - woke,
    };
    guard((), || {
        (installed.policy.slept)(slept);
        if slept.left < 0.0 {
            (installed.policy.starts)(-slept.left);
        }
    });
    woke
}

/// When the next step is due, by the game's clock, and whether the physics
/// makes none, since it is over or paused.
///
/// # Safety
///
/// `controller` is the physics' controller.
unsafe fn look(controller: usize) -> (f64, bool) {
    let place = |at: usize| std::ptr::with_exposed_provenance::<u8>(controller.wrapping_add(at));
    let due = controller.wrapping_add(layout::PHYSICS_STEP_END);
    let due = std::ptr::with_exposed_provenance::<f64>(due);
    // SAFETY: the time stands there, as the caller's contract says, and this thread alone writes it.
    let due = unsafe { due.read() };
    let marks = [
        layout::PHYSICS_OVER,
        layout::PHYSICS_MAY_PAUSE,
        layout::PHYSICS_PAUSED,
    ];
    // SAFETY: as above, for the three marks, a byte each that other threads set.
    let [over, may_pause, paused] = marks.map(|at| unsafe { place(at).read_volatile() } != 0);
    (due, over || (may_pause && paused))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicU64;

    use super::*;

    #[derive(Debug, PartialEq)]
    enum Told {
        Waits(f64),
        Slept(Slept),
        Starts(f64),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());
    /// The clock's readings to come, and the sleep to ask for.
    static CLOCK: Mutex<Vec<f64>> = Mutex::new(Vec::new());
    static ASKS: AtomicU64 = AtomicU64::new(0);

    fn tell(told: Told) {
        TOLD.lock().unwrap().push(told);
    }

    unsafe extern "system-unwind" fn clock() -> f64 {
        CLOCK.lock().unwrap().remove(0)
    }

    fn waits(left: f64) -> Option<f64> {
        tell(Told::Waits(left));
        let asks = f64::from_bits(ASKS.load(Ordering::Relaxed));
        assert!(asks < 100.0, "the policy fails");
        (asks > -1.0).then_some(asks)
    }

    #[test]
    fn the_thread_sleeps_only_while_a_step_is_still_to_come() {
        let policy = Policy {
            waits,
            slept: |slept| tell(Told::Slept(slept)),
            starts: |late| tell(Told::Starts(late)),
        };
        let installed = Installed {
            clock,
            timer: FineTimer::new().unwrap(),
            policy,
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(
            install(policy),
            Err(InstallError::AlreadyInstalled)
        ));
        let mut controller = vec![0.0_f64; layout::PHYSICS_OVER / 8 + 1];
        controller[layout::PHYSICS_STEP_END / 8] = 500.0;
        let marked = |places: &[usize]| {
            let mut own = controller.clone();
            for at in places {
                let word = own[at / 8].to_bits() | 1 << (8 * (at % 8));
                own[at / 8] = f64::from_bits(word);
            }
            own
        };
        let over = marked(&[layout::PHYSICS_OVER]);
        let paused = marked(&[layout::PHYSICS_MAY_PAUSE, layout::PHYSICS_PAUSED]);
        let may_pause = marked(&[layout::PHYSICS_MAY_PAUSE]);
        let mut none = controller.clone();
        none[layout::PHYSICS_STEP_END / 8] = f64::NAN;

        let run = |controller: &[f64], asks: f64, readings: &[f64]| {
            ASKS.store(asks.to_bits(), Ordering::Relaxed);
            *CLOCK.lock().unwrap() = readings.to_vec();
            // SAFETY: the stand in for the clock takes nothing, and the look only reads the controller handed over.
            let answer = unsafe { on_ask(controller.as_ptr().expose_provenance()) };
            assert!(CLOCK.lock().unwrap().is_empty());
            (answer, std::mem::take(&mut *TOLD.lock().unwrap()))
        };
        // the step is due since a while
        let own = run(&controller, 1.0, &[500.25]);
        assert_eq!(own, (500.25, vec![Told::Starts(0.25)]));
        // it is still to come, and the thread sleeps for a part of it
        let slept = Slept {
            asked: 1.0,
            took: 1.25,
            left: 0.75,
        };
        let own = run(&controller, 1.0, &[498.0, 499.25]);
        assert_eq!(own, (499.25, vec![Told::Waits(2.0), Told::Slept(slept)]));
        // the sleep ends behind the step's time
        let slept = Slept {
            asked: 1.0,
            took: 2.5,
            left: -0.5,
        };
        let told = vec![Told::Waits(2.0), Told::Slept(slept), Told::Starts(0.5)];
        assert_eq!(run(&controller, 1.0, &[498.0, 500.5]), (500.5, told));
        // nothing asked for, none at all, more than there is, or a policy that fails
        for asks in [-1.0, 0.0, 2.5, 200.0] {
            let own = run(&controller, asks, &[498.0]);
            assert_eq!(own, (498.0, vec![Told::Waits(2.0)]), "{asks}");
        }
        // the step's own moment is none that has passed
        let own = run(&controller, -1.0, &[500.0]);
        assert_eq!(own, (500.0, vec![Told::Waits(0.0)]));
        // the physics is over, or its time is none
        assert_eq!(run(&over, 1.0, &[498.0]), (498.0, vec![]));
        assert_eq!(run(&none, 1.0, &[498.0]), (498.0, vec![]));
        // it is paused, or the time of a step it no longer makes goes by
        assert_eq!(run(&paused, 1.0, &[498.0]), (498.0, vec![]));
        assert_eq!(run(&paused, 1.0, &[501.0]), (501.0, vec![]));
        assert_eq!(run(&over, 1.0, &[501.0]), (501.0, vec![]));
        // one mark alone is no pause
        let own = run(&may_pause, -1.0, &[498.0]);
        assert_eq!(own, (498.0, vec![Told::Waits(2.0)]));
        // the game's own way is asked for
        rest(true);
        assert_eq!(run(&controller, 1.0, &[498.0]), (498.0, vec![]));
        let own = run(&controller, 1.0, &[501.0]);
        assert_eq!(own, (501.0, vec![Told::Starts(1.0)]));
        rest(false);
        let own = run(&controller, -1.0, &[498.0]);
        assert_eq!(own, (498.0, vec![Told::Waits(2.0)]));
    }
}
