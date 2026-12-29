//! The steps of the physics and the moment a frame takes its cars from them,
//! at each known build's own spots. A development build listens to find what
//! has to move for a frame to show its own moment. Nothing here changes what
//! the game does.

pub mod places;
mod read;

use std::sync::OnceLock;

use engine::guard::guard;
use engine::patch::PatchError;
use game::{Unknown, running};

use self::places::Places;

pub use read::{Frame, Step};

/// Reads the frame loop's clock into the clock itself.
type Clock = unsafe extern "system-unwind" fn(clock: usize);

/// Takes a lock, 0 where that worked.
type Lock = unsafe extern "system-unwind" fn(lock: usize) -> i32;

/// Writes all cars of the physics into a controller's list.
type Leave = unsafe extern "system-unwind" fn(physics: usize, cars: usize);

/// Who hears of it, on the game's own threads, so each answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    /// How many cars of a step are copied.
    pub cars: usize,
    /// A frame starts, on the thread that draws.
    pub frame: fn(Frame),
    /// The frame takes the cars of the step that ends at this time. No step
    /// ends before it has them.
    pub taken: fn(end: f64),
    /// A step ends, on the physics' thread.
    pub step: fn(Step),
}

struct Installed {
    clock: Clock,
    lock: Lock,
    leave: Leave,
    listener: Listener,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why nothing is heard of the physics.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} keeps the physics' cars")]
    NotOnThisBuild(&'static str),
    #[error("the physics is already listened to")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then tells `listener` of each frame,
/// each taking of the cars and each step.
pub fn install(listener: Listener) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (image, version) = running()?;
    let steps = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&[
        steps.frame.place(),
        (steps.frame.thunk, &steps.clock_thunk_bytes),
        (steps.clock, &steps.clock_bytes),
        steps.ask.place(),
        (steps.copy, &steps.copy_bytes),
        steps.step.place(),
        (steps.end, &steps.end_bytes),
        (steps.time, &steps.time_bytes),
        (steps.car, &steps.car_bytes),
    ])?;
    let (clock, lock, leave) = (
        image.at(steps.frame.thunk)?,
        image.at(steps.ask.thunk)?,
        image.at(steps.step.thunk)?,
    );
    let installed = Installed {
        // SAFETY: the thunk goes to the clock's reading, whose bytes checked above take the clock alone, and its call reads nothing it answers.
        clock: unsafe { std::mem::transmute::<usize, Clock>(clock) },
        // SAFETY: the call checked above hands the thunk the lock alone and looks at the answer in `eax`.
        lock: unsafe { std::mem::transmute::<usize, Lock>(lock) },
        // SAFETY: the call checked above hands the thunk the physics and the list, and reads nothing it answers.
        leave: unsafe { std::mem::transmute::<usize, Leave>(leave) },
        listener,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let clock: Clock = on_clock;
    let lock: Lock = on_lock;
    let leave: Leave = on_leave;
    for (spot, ours) in [
        (&steps.frame, clock as usize),
        (&steps.ask, lock as usize),
        (&steps.step, leave as usize),
    ] {
        spot.go_to_ours(image, ours)?;
    }
    Ok(())
}

/// A frame starts. The game reads its clock first.
unsafe extern "system-unwind" fn on_clock(clock: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the game's own function with the argument the game passed.
    unsafe { (installed.clock)(clock) };
    guard((), || {
        if let Some(frame) = read::frame(clock) {
            (installed.listener.frame)(frame);
        }
    });
}

/// A frame takes the cars. It has the lock first, so no step changes them.
unsafe extern "system-unwind" fn on_lock(lock: usize) -> i32 {
    /// What the game takes for a lock it did not get.
    const NOT_LOCKED: i32 = 1;
    let Some(installed) = INSTALLED.get() else {
        return NOT_LOCKED;
    };
    // SAFETY: the game's own function with the argument the game passed.
    let answer = unsafe { (installed.lock)(lock) };
    guard((), || {
        if let Some(end) = read::cars_time(lock).filter(|_| answer == 0) {
            (installed.listener.taken)(end);
        }
    });
    answer
}

/// A step ends. The game writes its cars first, under the same lock.
unsafe extern "system-unwind" fn on_leave(physics: usize, cars: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.leave)(physics, cars) };
    guard((), || {
        if let Some(step) = read::step(cars, installed.listener.cars) {
            (installed.listener.step)(step);
        }
    });
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use physics::interpolation::places::{FRAME_CLOCK_TOOK, PHYSICS_CARS_TIME};
    use physics::shared::PHYSICS_STEP_END;

    use super::places::{FRAME_CLOCK_NOW, PHYSICS_CARS, PHYSICS_LOCK};
    use super::*;

    /// What the stand ins for the game's functions and the listener were
    /// told, in order.
    #[derive(Debug, PartialEq)]
    enum Told {
        Clock(usize),
        Frame(Frame),
        Lock(usize),
        Taken(f64),
        Leave(usize, usize),
        Step(f64, usize),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    fn tell(told: Told) {
        TOLD.lock().unwrap().push(told);
    }

    fn told() -> Vec<Told> {
        std::mem::take(&mut *TOLD.lock().unwrap())
    }

    unsafe extern "system-unwind" fn clock(clock: usize) {
        tell(Told::Clock(clock));
    }

    /// A lock that is taken where it lies at an even place.
    unsafe extern "system-unwind" fn lock(lock: usize) -> i32 {
        tell(Told::Lock(lock));
        i32::from(!lock.is_multiple_of(2))
    }

    unsafe extern "system-unwind" fn leave(physics: usize, cars: usize) {
        tell(Told::Leave(physics, cars));
    }

    #[test]
    fn the_game_s_calls_go_on_and_the_listener_hears_after_each() {
        let listener = Listener {
            cars: 2,
            frame: |frame| tell(Told::Frame(frame)),
            taken: |end| tell(Told::Taken(end)),
            step: |step| tell(Told::Step(step.end, step.cars)),
        };
        let installed = Installed {
            clock,
            lock,
            leave,
            listener,
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(
            install(listener),
            Err(InstallError::AlreadyInstalled)
        ));

        let mut read = [0.0_f64; FRAME_CLOCK_TOOK / 8 + 1];
        read[FRAME_CLOCK_NOW / 8] = 500.0;
        let at = read.as_ptr().addr();
        // SAFETY: the stand in and the reading only look at the clock above.
        unsafe { on_clock(at) };
        let frame = Frame {
            now: 500.0,
            took: 0.0,
        };
        assert_eq!(told(), [Told::Clock(at), Told::Frame(frame)]);
        // SAFETY: as above, and no clock lies at 8.
        unsafe { on_clock(8) };
        assert_eq!(told(), [Told::Clock(8)]);

        // a controller with no cars, whose list starts and ends at nothing
        let mut controller = vec![0.0_f64; PHYSICS_LOCK / 8 + 1];
        controller[PHYSICS_CARS_TIME / 8] = 497.0;
        controller[PHYSICS_STEP_END / 8] = 500.0;
        let controller = controller.as_ptr().addr();
        let at = controller + PHYSICS_LOCK;
        // SAFETY: the stand in and the reading only look at the controller above.
        assert_eq!(unsafe { on_lock(at) }, 0);
        assert_eq!(told(), [Told::Lock(at), Told::Taken(497.0)]);
        // a lock the game did not get
        // SAFETY: as above.
        assert_eq!(unsafe { on_lock(at + 1) }, 1);
        assert_eq!(told(), [Told::Lock(at + 1)]);

        let cars = controller + PHYSICS_CARS;
        // SAFETY: as above.
        unsafe { on_leave(3, cars) };
        assert_eq!(told(), [Told::Leave(3, cars), Told::Step(500.0, 0)]);
        // SAFETY: as above, and no list lies at 8.
        unsafe { on_leave(3, 8) };
        assert_eq!(told(), [Told::Leave(3, 8)]);
    }
}
