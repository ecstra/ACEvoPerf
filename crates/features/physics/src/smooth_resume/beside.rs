//! A page that was built beside the frames of a world that cannot stand, and
//! what the log says of it.

use std::time::{Duration, Instant};

/// A page whose building took more than one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beside {
    /// The end of the first frame that went on without it.
    since: Instant,
    /// The frames that went on without it.
    frames: u32,
    /// The longest a frame waited for it.
    longest: Duration,
    /// Whether the game wanted something of its pages meanwhile, so that a
    /// frame waited for the rest of it.
    was_wanted: bool,
}

/// All of them in a session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pages: u32,
    frames: u32,
    longest: Duration,
    wanted: u32,
}

impl Beside {
    /// A page the first frame goes on without.
    pub fn new(now: Instant) -> Beside {
        Beside {
            since: now,
            frames: 0,
            longest: Duration::ZERO,
            was_wanted: false,
        }
    }

    /// A frame `waited` for it and goes on without it.
    pub fn frame(&mut self, waited: Duration) {
        self.frames = self.frames.saturating_add(1);
        self.waited(waited);
    }

    /// The game wanted something, and a frame `waited` for the rest.
    pub fn wanted(&mut self, waited: Duration) {
        self.was_wanted = true;
        self.waited(waited);
    }

    /// The last frame `waited` for it.
    pub fn waited(&mut self, waited: Duration) {
        self.longest = self.longest.max(waited);
    }

    /// Whether the log has a line of its own for it. A page as those of the
    /// map takes a frame or two more now and then, which are only counted.
    pub fn has_a_line(&self) -> bool {
        /// A driving screen takes ten and more.
        const LEAST: u32 = 4;
        self.frames >= LEAST || self.was_wanted
    }

    /// What the log says of it once it is built.
    pub fn line(&self, now: Instant) -> String {
        let took = now.saturating_duration_since(self.since).as_secs_f64();
        let wanted = if self.was_wanted {
            ", as the game wanted it at once"
        } else {
            ""
        };
        format!(
            "a page was built beside {} frames in {took:.2} s, and a frame waited {:.1} ms for it at most{wanted}",
            self.frames,
            self.longest.as_secs_f64() * 1_000.0
        )
    }
}

impl Totals {
    pub const fn new() -> Totals {
        Totals {
            pages: 0,
            frames: 0,
            longest: Duration::ZERO,
            wanted: 0,
        }
    }

    pub fn add(&mut self, page: &Beside) {
        self.pages = self.pages.saturating_add(1);
        self.frames = self.frames.saturating_add(page.frames);
        self.longest = self.longest.max(page.longest);
        self.wanted = self.wanted.saturating_add(u32::from(page.was_wanted));
    }

    /// The last line of the log, where there were any. `alone` is how often a
    /// script went on by itself.
    pub fn summary(&self, alone: u32) -> Option<String> {
        (self.pages > 0).then(|| {
            format!(
                "on servers {} pages were built beside {} frames, which waited {:.1} ms at most, {} of them wanted at once and {alone} that went on by themselves",
                self.pages,
                self.frames,
                self.longest.as_secs_f64() * 1_000.0,
                self.wanted
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn micros(micros: u64) -> Duration {
        Duration::from_micros(micros)
    }

    #[test]
    fn a_page_tells_its_frames_and_the_longest_wait() {
        let now = Instant::now();
        let mut page = Beside::new(now);
        page.frame(micros(3_100));
        page.frame(micros(4_240));
        page.frame(micros(3_000));
        page.waited(micros(1_500));
        assert_eq!(
            page.line(now + micros(262_000)),
            "a page was built beside 3 frames in 0.26 s, and a frame waited 4.2 ms for it at most"
        );
        page.wanted(micros(61_000));
        assert_eq!(
            page.line(now + micros(262_000)),
            "a page was built beside 3 frames in 0.26 s, and a frame waited 61.0 ms for it at most, as the game wanted it at once"
        );
    }

    #[test]
    fn a_page_of_a_frame_or_two_has_no_line() {
        let mut page = Beside::new(Instant::now());
        for _ in 0..3 {
            page.frame(micros(3_000));
        }
        assert!(!page.has_a_line());
        let mut wanted = page;
        wanted.wanted(micros(9_000));
        assert!(wanted.has_a_line());
        page.frame(micros(3_000));
        assert!(page.has_a_line());
    }

    #[test]
    fn a_session_tells_all_of_them() {
        let mut totals = Totals::new();
        assert_eq!(totals.summary(0), None);
        let mut first = Beside::new(Instant::now());
        first.frame(micros(5_500));
        first.frame(micros(3_000));
        let mut second = first;
        second.frame(micros(3_000));
        second.wanted(micros(20_000));
        totals.add(&first);
        totals.add(&second);
        assert_eq!(
            totals.summary(1).unwrap(),
            "on servers 2 pages were built beside 5 frames, which waited 20.0 ms at most, 1 of them wanted at once and 1 that went on by themselves"
        );
    }
}
