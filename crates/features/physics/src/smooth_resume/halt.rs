//! Has the job of the game's pages stop between two steps of a page's script
//! and go on in a later frame. The frame's own thread asks for it, the job
//! stands on its own thread, and only one of the two runs from then on until
//! the frame's thread lets the job go on.

use std::hint;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

const RUNS: u8 = 0;
const ASKED: u8 = 1;
const STANDS: u8 = 2;

#[derive(Default)]
pub struct Halt {
    stage: AtomicU8,
    lock: Mutex<()>,
    changed: Condvar,
}

/// What became of the job at one step of its script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nobody asked it to stop.
    Ran,
    /// It stood until it was let go on.
    Stood,
    /// It went on by itself, since nobody let it.
    Left,
}

/// How a frame's waiting for the job ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The job is done.
    Done,
    /// It stands, and the frame goes on without it.
    Stands,
}

impl Halt {
    pub const fn new() -> Halt {
        Halt {
            stage: AtomicU8::new(RUNS),
            lock: Mutex::new(()),
            changed: Condvar::new(),
        }
    }

    /// The job is to stop at its next step.
    fn ask(&self) {
        self.stage.store(ASKED, Ordering::Release);
    }

    /// Whether the job stands.
    pub fn stands(&self) -> bool {
        self.stage.load(Ordering::Acquire) == STANDS
    }

    /// Lets the job go on, or takes back that it is to stop.
    pub fn go_on(&self) {
        let _held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.stage.store(RUNS, Ordering::Release);
        self.changed.notify_all();
    }

    /// A step of the job's script, on the job's own thread. Where it is to
    /// stop it stands here until it is let go on, or for `longest`, so that a
    /// frame's thread that waits for something the job holds goes on too.
    pub fn step(&self, longest: Duration) -> Step {
        let asked = self
            .stage
            .compare_exchange(ASKED, STANDS, Ordering::AcqRel, Ordering::Relaxed);
        if asked.is_err() {
            return Step::Ran;
        }
        let held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let _held = self
            .changed
            .wait_timeout_while(held, longest, |()| self.stands())
            .unwrap_or_else(PoisonError::into_inner);
        // nobody can let it go on while the lock is held here
        if self.stands() {
            self.stage.store(RUNS, Ordering::Release);
            return Step::Left;
        }
        Step::Stood
    }

    /// The frame's own thread waits for the job. Once it has for `budget`, and
    /// as soon as the job is `within_reach`, the job is asked to stop and
    /// `interrupt` has its script come by at a step. `help` does another job
    /// meanwhile and says whether there was any.
    pub fn wait(
        &self,
        budget: Duration,
        is_done: impl Fn() -> bool,
        mut within_reach: impl FnMut() -> bool,
        interrupt: impl Fn(),
        mut help: impl FnMut() -> bool,
    ) -> End {
        let start = Instant::now();
        let mut asked = false;
        while !is_done() {
            if self.stands() {
                return End::Stands;
            }
            let is_late = budget.checked_sub(start.elapsed()).is_none();
            if !asked && is_late && within_reach() {
                asked = true;
                // first the word, since the script may come by at once
                self.ask();
                interrupt();
            }
            if help() {
                continue;
            }
            hint::spin_loop();
        }
        if asked {
            self.go_on();
        }
        End::Done
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU32};
    use std::thread;

    use super::*;

    const LONG: Duration = Duration::from_secs(10);
    const SHORT: Duration = Duration::from_millis(2);

    fn spin_until(done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < LONG, "nothing happened");
            thread::yield_now();
        }
    }

    #[test]
    fn a_job_nobody_asks_runs_through() {
        let halt = Halt::new();
        assert_eq!(halt.step(LONG), Step::Ran);
        assert!(!halt.stands());
    }

    #[test]
    fn a_job_that_is_asked_stands_until_it_is_let_go_on() {
        let halt = Halt::new();
        halt.ask();
        assert!(!halt.stands());
        thread::scope(|scope| {
            let job = scope.spawn(|| (halt.step(LONG), halt.step(LONG)));
            spin_until(|| halt.stands());
            halt.go_on();
            // it is asked once for each time it stands
            assert_eq!(job.join().unwrap(), (Step::Stood, Step::Ran));
        });
        assert!(!halt.stands());
    }

    #[test]
    fn a_job_nobody_lets_go_on_goes_on_by_itself() {
        let halt = Halt::new();
        halt.ask();
        let start = Instant::now();
        assert_eq!(halt.step(Duration::from_millis(20)), Step::Left);
        assert!(start.elapsed() >= Duration::from_millis(20));
        assert!(!halt.stands());
        assert_eq!(halt.step(LONG), Step::Ran);
    }

    #[test]
    fn a_wait_ends_with_the_job_and_leaves_nobody_asked() {
        let halt = Halt::new();
        let (left, asked) = (AtomicU32::new(3), AtomicU32::new(0));
        let help = || {
            left.fetch_sub(1, Ordering::Relaxed);
            true
        };
        let end = halt.wait(
            Duration::ZERO,
            || left.load(Ordering::Relaxed) == 0,
            || true,
            || {
                asked.fetch_add(1, Ordering::Relaxed);
            },
            help,
        );
        assert_eq!((end, asked.into_inner()), (End::Done, 1));
        // the script comes by too late
        assert_eq!(halt.step(LONG), Step::Ran);
    }

    #[test]
    fn a_job_is_asked_once_its_time_is_up_and_it_can_be_reached() {
        let halt = Halt::new();
        let (looks, asked) = (AtomicU32::new(0), AtomicBool::new(false));
        let start = Instant::now();
        let end = halt.wait(
            SHORT,
            || asked.load(Ordering::Relaxed),
            // out of reach the first two times
            || looks.fetch_add(1, Ordering::Relaxed) == 2,
            || {
                assert!(start.elapsed() >= SHORT);
                asked.store(true, Ordering::Relaxed);
            },
            || {
                assert!(start.elapsed() < LONG);
                false
            },
        );
        assert_eq!((end, looks.into_inner()), (End::Done, 3));
    }

    /// A job of 400 steps over many frames. It never takes one while the
    /// frame's thread is at work on its own, and every step is taken once.
    #[test]
    fn the_job_and_the_frame_take_turns() {
        const STEPS: u32 = 400;
        let halt = Halt::new();
        let (taken, done) = (AtomicU32::new(0), AtomicBool::new(false));
        // whether the frame's thread is where the job may not run
        let alone = AtomicBool::new(false);
        let mut stood = 0;
        thread::scope(|scope| {
            scope.spawn(|| {
                for _ in 0..STEPS {
                    assert_ne!(halt.step(LONG), Step::Left);
                    assert!(!alone.load(Ordering::SeqCst));
                    let start = Instant::now();
                    while start.elapsed() < Duration::from_micros(20) {
                        hint::spin_loop();
                    }
                    assert!(!alone.load(Ordering::SeqCst));
                    taken.fetch_add(1, Ordering::Relaxed);
                }
                done.store(true, Ordering::SeqCst);
            });
            let is_done = || done.load(Ordering::SeqCst);
            let start = Instant::now();
            let no_help = || {
                assert!(start.elapsed() < LONG, "it never ends");
                false
            };
            for _ in 0..STEPS {
                let budget = Duration::from_micros(50);
                if halt.wait(budget, is_done, || true, || {}, no_help) == End::Done {
                    break;
                }
                stood += 1;
                alone.store(true, Ordering::SeqCst);
                let start = Instant::now();
                while start.elapsed() < Duration::from_micros(100) {
                    hint::spin_loop();
                }
                alone.store(false, Ordering::SeqCst);
                halt.go_on();
            }
            halt.go_on();
        });
        assert_eq!(taken.into_inner(), STEPS);
        assert!(stood > 10, "it stood {stood} times");
    }
}
