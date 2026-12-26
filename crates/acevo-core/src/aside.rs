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

/// How many were dropped, for the summary at the end of the log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// Those the thread dropped, and the longest one took there.
    pub aside: u64,
    pub longest: Duration,
    /// Those that the one who handed them over dropped itself, since too
    /// many waited.
    pub at_once: u64,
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

    /// What was dropped so far.
    pub fn totals(&self) -> Totals {
        let of = |count: &AtomicU64| count.load(Ordering::Relaxed);
        Totals {
            aside: of(&self.counts.aside),
            longest: Duration::from_micros(of(&self.counts.longest)),
            at_once: of(&self.counts.at_once),
        }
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
        assert_eq!(aside.totals(), Totals::default());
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
            aside.totals(),
            Totals {
                aside: 3,
                longest: Duration::from_micros(14_250),
                at_once: 1,
            }
        );
    }
}
