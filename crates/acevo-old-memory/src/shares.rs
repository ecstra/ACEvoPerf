//! How many textures and buffers go back to the card in one frame, and what
//! that came to over a session.

use std::time::Duration;

use acevo_hook::old_memory::Share;

/// What a frame may spend on it.
const A_FRAME: Duration = Duration::from_millis(1);

/// In how many frames a line is gone at the latest where each of it takes
/// long, so it never grows without an end.
const FRAMES: usize = 30;

/// The most bytes that may wait. A world that ends leaves far more, and the
/// next one needs the room.
const MOST: u64 = 128 * 1024 * 1024;

/// Whether the frame gives back one more.
pub fn go_on(share: &Share) -> bool {
    share.waiting > MOST || share.given < share.line.div_ceil(FRAMES) || share.spent < A_FRAME
}

/// What a session's frames gave back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    given: u64,
    frames: u64,
    /// The longest a frame spent on it.
    longest: Duration,
    /// The most that stood in line as a frame began with it.
    most: usize,
}

impl Totals {
    pub const fn new() -> Totals {
        Totals {
            given: 0,
            frames: 0,
            longest: Duration::ZERO,
            most: 0,
        }
    }

    /// A frame is done with its share.
    pub fn done(&mut self, share: &Share) {
        let given = u64::try_from(share.given).unwrap_or(u64::MAX);
        self.given = self.given.saturating_add(given);
        self.frames = self.frames.saturating_add(1);
        self.longest = self.longest.max(share.spent);
        self.most = self.most.max(share.line);
    }

    /// The line for the end of the log.
    pub fn summary(&self) -> String {
        if self.frames == 0 {
            return "no old textures or buffers were given back".to_owned();
        }
        format!(
            "{} old textures and buffers were given back in {} frames, {:.2} ms in one at most, with up to {} in line",
            self.given,
            self.frames,
            self.longest.as_secs_f64() * 1_000.0,
            self.most
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1024 * 1024;

    fn share(line: usize, given: usize, waiting: u64, micros: u64) -> Share {
        Share {
            line,
            given,
            waiting,
            spent: Duration::from_micros(micros),
        }
    }

    #[test]
    fn a_frame_goes_on_for_a_millisecond_and_with_a_thirtieth_of_the_line() {
        for (own, more) in [
            // at least one, however long the frame has been at it
            (share(1, 0, MB, 0), true),
            (share(1, 0, MB, 9_000), true),
            // while there is time
            (share(100, 60, MB, 999), true),
            (share(100, 60, MB, 1_000), false),
            // a thirtieth of the line, a part of one counted as one
            (share(100, 3, MB, 9_000), true),
            (share(100, 4, MB, 9_000), false),
            (share(90, 2, MB, 9_000), true),
            (share(90, 3, MB, 9_000), false),
            // and down to 128 MB whatever it takes
            (share(100, 4, 128 * MB, 9_000), false),
            (share(100, 4, 128 * MB + 1, 9_000), true),
        ] {
            assert_eq!(go_on(&own), more, "{own:?}");
        }
    }

    /// Has the frames give back a line of textures of so many bytes each,
    /// each of which takes so long, and says what each frame did.
    fn frames(count: usize, bytes: u64, micros: u64) -> Vec<Share> {
        let mut left = count;
        let mut frames = Vec::new();
        while left > 0 {
            let mut own = share(left, 0, 0, 0);
            loop {
                own.waiting = bytes * u64::try_from(left).unwrap();
                if left == 0 || !go_on(&own) {
                    break;
                }
                own.spent += Duration::from_micros(micros);
                own.given += 1;
                left -= 1;
            }
            frames.push(own);
            assert!(frames.len() <= count, "a frame gave back nothing");
        }
        frames
    }

    #[test]
    fn the_textures_of_one_pass_are_gone_before_the_next_and_hold_no_frame_up() {
        // 128 is the most a pass makes anew, and in the owner's drive one took some 0.2 ms
        let frames = frames(128, MB / 4, 200);
        assert!(frames.len() < 40, "{}", frames.len());
        for own in frames {
            assert!(own.spent <= Duration::from_micros(1_200), "{own:?}");
        }
    }

    #[test]
    fn a_world_that_ends_makes_its_room_at_once() {
        let frames = frames(4_000, MB, 50);
        assert_eq!(frames[0].waiting, 128 * MB);
        // and the rest goes within a second
        assert!(frames.len() < 30, "{}", frames.len());
    }

    #[test]
    fn slow_ones_go_one_at_a_time() {
        let frames = frames(20, MB, 4_000);
        assert_eq!(frames.len(), 20);
    }

    #[test]
    fn the_summary_says_how_many_went_and_what_a_frame_spent_on_it() {
        let mut totals = Totals::new();
        assert_eq!(
            totals.summary(),
            "no old textures or buffers were given back"
        );
        totals.done(&share(128, 6, 0, 1_140));
        totals.done(&share(122, 5, 0, 1_020));
        assert_eq!(
            totals.summary(),
            "11 old textures and buffers were given back in 2 frames, 1.14 ms in one at most, with up to 128 in line"
        );
    }
}
