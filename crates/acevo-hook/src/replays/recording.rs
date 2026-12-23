//! What the game's replay recorder holds, read from the game's platform
//! object.

use acevo_sys::game::layout;

use crate::process::{read_memory, read_pointer, read_words};

/// The drive the game has recorded so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recording {
    /// Its length, or nothing where no world is loaded or nothing of it was
    /// recorded yet.
    pub seconds: Option<f64>,
    /// Whether the game has a save to do that it was asked for.
    pub save_asked: bool,
}

impl Recording {
    /// Reads the recorder of the world `platform` has loaded.
    pub(super) fn read(platform: usize) -> Recording {
        let mut asked = [0];
        let read = platform
            .checked_add(layout::PLATFORM_SAVE_ASKED)
            .is_some_and(|at| read_memory(at, &mut asked));
        Recording {
            seconds: length(platform),
            save_asked: read && asked != [0],
        }
    }
}

fn length(platform: usize) -> Option<f64> {
    let world = read_pointer(platform.checked_add(layout::PLATFORM_WORLD)?)?;
    let recorder = read_pointer(world.checked_add(layout::WORLD_RECORDER)?)?;
    let moment = |at: usize| {
        let [bits] = read_words(recorder.checked_add(at)?)?;
        Some(f64::from_bits(bits))
    };
    let seconds = moment(layout::RECORDER_LAST)? - moment(layout::RECORDER_FIRST)?;
    (seconds.is_finite() && seconds > 0.0).then_some(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A platform object, its world and the world's recorder, laid out as the
    /// game's.
    struct Laid {
        platform: Vec<u8>,
        _world: Vec<u8>,
        _recorder: Vec<u8>,
    }

    fn put(buffer: &mut [u8], at: usize, bytes: &[u8]) {
        buffer[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn laid(first: f64, last: f64, asked: u8) -> Laid {
        let mut recorder = vec![0_u8; layout::RECORDER_FIRST + 8];
        put(&mut recorder, layout::RECORDER_FIRST, &first.to_le_bytes());
        put(&mut recorder, layout::RECORDER_LAST, &last.to_le_bytes());
        let mut world = vec![0_u8; layout::WORLD_RECORDER + 8];
        put(
            &mut world,
            layout::WORLD_RECORDER,
            &recorder.as_ptr().addr().to_le_bytes(),
        );
        let mut platform = vec![0_u8; layout::PLATFORM_WORLD + 8];
        put(
            &mut platform,
            layout::PLATFORM_WORLD,
            &world.as_ptr().addr().to_le_bytes(),
        );
        put(&mut platform, layout::PLATFORM_SAVE_ASKED, &[asked]);
        Laid {
            platform,
            _world: world,
            _recorder: recorder,
        }
    }

    #[test]
    fn the_length_runs_from_the_first_to_the_last_moment_kept() {
        for (first, last, asked, seconds, save_asked) in [
            (0.0, 125.5, 0, Some(125.5), false),
            (310.25, 1310.25, 1, Some(1000.0), true),
            (12.0, 12.0, 0, None, false),
            (12.0, 3.0, 0, None, false),
            (0.0, f64::NAN, 0, None, false),
            (0.0, f64::INFINITY, 1, None, true),
        ] {
            let laid = laid(first, last, asked);
            assert_eq!(
                Recording::read(laid.platform.as_ptr().addr()),
                Recording {
                    seconds,
                    save_asked
                },
                "from {first} to {last}"
            );
        }
    }

    #[test]
    fn a_platform_with_no_world_has_nothing_recorded() {
        let mut laid = laid(0.0, 60.0, 0);
        put(&mut laid.platform, layout::PLATFORM_WORLD, &[0; 8]);
        assert_eq!(
            Recording::read(laid.platform.as_ptr().addr()),
            Recording {
                seconds: None,
                save_asked: false
            }
        );
    }

    #[test]
    fn a_platform_that_cannot_be_read_has_nothing_recorded() {
        assert_eq!(
            Recording::read(0x1000),
            Recording {
                seconds: None,
                save_asked: false
            }
        );
    }
}
