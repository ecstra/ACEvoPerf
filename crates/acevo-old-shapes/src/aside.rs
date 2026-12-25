//! A thread that drops what it is handed, in the order it came, so that
//! whoever hands it over does not wait for it.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// What was dropped and where.
#[derive(Debug, Default)]
struct Counts {
    aside: AtomicU64,
    /// The longest one took there, in microseconds.
    longest: AtomicU64,
    /// Those that the one who handed them over dropped itself.
    at_once: AtomicU64,
}

/// The way to the thread, which runs until the process ends.
#[derive(Debug)]
pub struct Aside<T> {
    sender: SyncSender<T>,
    counts: Arc<Counts>,
    _dropping: JoinHandle<()>,
}

impl<T: Send + 'static> Aside<T> {
    /// Starts the thread, for which at most `waiting` may wait.
    pub fn start(name: &str, waiting: usize) -> io::Result<Aside<T>> {
        let (sender, receiver) = sync_channel(waiting);
        let counts = Arc::new(Counts::default());
        let own = Arc::clone(&counts);
        let dropping = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || drop_each(&receiver, &own))?;
        Ok(Aside {
            sender,
            counts,
            _dropping: dropping,
        })
    }

    /// Hands one over and answers at once. Where too many wait it is dropped
    /// right here.
    pub fn take(&self, one: T) {
        if let Err(error) = self.sender.try_send(one) {
            self.counts.at_once.fetch_add(1, Ordering::Relaxed);
            drop(error);
        }
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        let of = |count: &AtomicU64| count.load(Ordering::Relaxed);
        let (aside, at_once) = (of(&self.counts.aside), of(&self.counts.at_once));
        if aside == 0 && at_once == 0 {
            return "the physics was done with no solid shapes".to_owned();
        }
        let longest = Duration::from_micros(of(&self.counts.longest));
        format!(
            "{aside} groups of solid shapes were deleted beside the physics, the longest in {:.1} ms, and {at_once} by the physics itself",
            longest.as_secs_f64() * 1_000.0
        )
    }
}

fn drop_each<T>(receiver: &Receiver<T>, counts: &Counts) {
    for one in receiver {
        let since = Instant::now();
        drop(one);
        let took = u64::try_from(since.elapsed().as_micros()).unwrap_or(u64::MAX);
        counts.longest.fetch_max(took, Ordering::Relaxed);
        counts.aside.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Sender};
    use std::thread::ThreadId;

    use super::*;

    /// Says which one it is and where it is dropped. One with a gate says
    /// first that it is there and waits.
    struct Told {
        number: u32,
        gate: Option<(Sender<()>, mpsc::Receiver<()>)>,
        tell: Sender<(u32, ThreadId)>,
    }

    impl Drop for Told {
        fn drop(&mut self) {
            if let Some((there, may)) = &self.gate {
                there.send(()).unwrap();
                // one dropped by the test's own thread would wait for good
                may.recv_timeout(Duration::from_secs(2)).unwrap();
            }
            let row = (self.number, thread::current().id());
            self.tell.send(row).unwrap();
        }
    }

    #[test]
    fn each_is_dropped_aside_in_its_order_and_where_too_many_wait_right_here() {
        let (tell, heard) = mpsc::channel();
        let (there, is_there) = mpsc::channel();
        let (go, may) = mpsc::channel();
        let told = |number, gate| Told {
            number,
            gate,
            tell: tell.clone(),
        };
        let aside = Aside::start("aside", 2).unwrap();
        assert_eq!(aside.summary(), "the physics was done with no solid shapes");
        // the first holds the thread up while two wait
        aside.take(told(0, Some((there, may))));
        is_there.recv().unwrap();
        let since = Instant::now();
        aside.take(told(1, None));
        aside.take(told(2, None));
        assert!(heard.try_recv().is_err());
        // a fourth finds no room
        let here = thread::current().id();
        aside.take(told(3, None));
        assert_eq!(heard.try_recv(), Ok((3, here)));
        while since.elapsed() < Duration::from_millis(3) {
            thread::yield_now();
        }
        go.send(()).unwrap();
        let rows: Vec<_> = heard.iter().take(3).collect();
        assert_eq!(rows.iter().map(|row| row.0).collect::<Vec<_>>(), [0, 1, 2]);
        assert!(rows.iter().all(|row| row.1 != here));
        while aside.counts.aside.load(Ordering::Relaxed) < 3 {
            thread::yield_now();
        }
        assert!(aside.counts.longest.load(Ordering::Relaxed) >= 3_000);
        aside.counts.longest.store(14_250, Ordering::Relaxed);
        assert_eq!(
            aside.summary(),
            "3 groups of solid shapes were deleted beside the physics, the longest in 14.2 ms, and 1 by the physics itself"
        );
    }

    #[test]
    fn one_that_the_thread_had_no_room_for_is_in_the_summary() {
        let aside = Aside::start("aside", 0).unwrap();
        aside.counts.at_once.store(2, Ordering::Relaxed);
        assert_eq!(
            aside.summary(),
            "0 groups of solid shapes were deleted beside the physics, the longest in 0.0 ms, and 2 by the physics itself"
        );
        aside.take(());
    }
}
