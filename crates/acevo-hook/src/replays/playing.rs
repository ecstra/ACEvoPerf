//! Where a replay that plays stands, read from the game's platform object.

use acevo_sys::game::layout;

use crate::process::{read_memory, read_pointer, read_words};

/// A replay that plays or is paused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    /// The second it stands at, counted from its start.
    pub at: f64,
    /// How many seconds it is long.
    pub length: f64,
}

/// The replay the platform object plays.
pub(super) fn replay(platform: usize) -> Option<usize> {
    let replay = read_pointer(platform.checked_add(layout::PLATFORM_REPLAY)?)?;
    let mut playing = [0];
    let read = read_memory(replay.checked_add(layout::REPLAY_PLAYING)?, &mut playing);
    (read && playing != [0]).then_some(replay)
}

impl Playing {
    /// Reads where the replay `platform` plays stands, or nothing where it
    /// plays none.
    pub(super) fn read(platform: usize) -> Option<Playing> {
        let replay = replay(platform)?;
        let moment = |at: usize| {
            let [bits] = read_words(replay.checked_add(at)?)?;
            Some(f64::from_bits(bits))
        };
        let start = moment(layout::REPLAY_START)? + moment(layout::REPLAY_OFFSET)?;
        let at = moment(layout::REPLAY_AT)? - start;
        let length = moment(layout::REPLAY_END)? - start;
        (at.is_finite() && length.is_finite() && length > 0.0).then_some(Playing { at, length })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A platform object and its replay, laid out as the game's.
    struct Laid {
        platform: Vec<u8>,
        replay: Vec<u8>,
    }

    fn put(buffer: &mut [u8], at: usize, bytes: &[u8]) {
        buffer[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn laid(start: f64, offset: f64, at: f64, end: f64) -> Laid {
        let mut replay = vec![0_u8; layout::REPLAY_PLAYING + 1];
        for (place, moment) in [
            (layout::REPLAY_START, start),
            (layout::REPLAY_OFFSET, offset),
            (layout::REPLAY_AT, at),
            (layout::REPLAY_END, end),
        ] {
            put(&mut replay, place, &moment.to_le_bytes());
        }
        put(&mut replay, layout::REPLAY_PLAYING, &[1]);
        let mut platform = vec![0_u8; layout::PLATFORM_REPLAY + 8];
        put(
            &mut platform,
            layout::PLATFORM_REPLAY,
            &replay.as_ptr().addr().to_le_bytes(),
        );
        Laid { platform, replay }
    }

    #[test]
    fn the_place_and_the_length_count_from_the_replay_s_start() {
        for (start, offset, at, end, place, length) in [
            (0.0, 0.0, 52.0, 202.0, 52.0, 202.0),
            (30.0, 0.0, 82.0, 232.0, 52.0, 202.0),
            (30.0, 2.0, 82.0, 232.0, 50.0, 200.0),
        ] {
            let laid = laid(start, offset, at, end);
            let platform = laid.platform.as_ptr().addr();
            assert_eq!(replay(platform), Some(laid.replay.as_ptr().addr()));
            assert_eq!(
                Playing::read(platform),
                Some(Playing { at: place, length }),
                "at {at} from {start}"
            );
        }
    }

    #[test]
    fn a_platform_that_plays_nothing_gives_nothing() {
        let mut none = laid(0.0, 0.0, 52.0, 202.0);
        put(&mut none.platform, layout::PLATFORM_REPLAY, &[0; 8]);
        let mut over = laid(0.0, 0.0, 52.0, 202.0);
        put(&mut over.replay, layout::REPLAY_PLAYING, &[0]);
        for laid in [&none, &over] {
            let platform = laid.platform.as_ptr().addr();
            assert_eq!(replay(platform), None);
            assert_eq!(Playing::read(platform), None);
        }
        assert_eq!(Playing::read(0x1000), None);
    }

    #[test]
    fn a_replay_with_no_length_gives_nothing() {
        for end in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            let laid = laid(0.0, 0.0, 0.0, end);
            assert_eq!(
                Playing::read(laid.platform.as_ptr().addr()),
                None,
                "to {end}"
            );
        }
    }
}
