//! Which page the menu is on, handed from the game's helper that runs the
//! menu's engine to the game's main loop, which loads the car pictures and
//! empties their store.

use std::sync::atomic::{AtomicBool, Ordering};

use acevo_sys::game::{DRIVING_PAGE, MAP_PAGE, layout};

use crate::process::{read_memory, read_pointer, read_words};

/// Set as the driving screen has loaded, until the main loop asks.
static OPENED: AtomicBool = AtomicBool::new(false);

/// Whether the menu shows the map of free roam.
static MAP: AtomicBool = AtomicBool::new(false);

/// A page of this address has loaded. It says by itself which part of it it
/// shows, so until then it is not the map.
pub(super) fn loaded(address: &[u8]) {
    MAP.store(false, Ordering::Release);
    let drives = address
        .windows(DRIVING_PAGE.len())
        .any(|part| part == DRIVING_PAGE);
    if drives {
        OPENED.store(true, Ordering::Release);
    }
}

/// Whether the driving screen opened since this was last asked.
pub(super) fn opened() -> bool {
    // most frames only look, since a swap takes the line from the other thread
    OPENED.load(Ordering::Relaxed) && OPENED.swap(false, Ordering::Acquire)
}

/// The menu told its state, which stands at `state`.
pub(super) fn told(state: usize) {
    MAP.store(names_the_map(state).unwrap_or(false), Ordering::Release);
}

/// Whether the menu shows the map.
pub(super) fn is_the_map() -> bool {
    MAP.load(Ordering::Acquire)
}

/// Whether the page's name in a state is the map's, or nothing where there is
/// no state to read.
fn names_the_map(state: usize) -> Option<bool> {
    let string = read_pointer(state.checked_add(layout::STATE_MENU)?)?;
    let [length, room] = read_words(string.checked_add(layout::STRING_LENGTH)?)?;
    if length != MAP_PAGE.len() as u64 {
        return Some(false);
    }
    let text = if room > layout::STRING_OWN_ROOM {
        read_pointer(string)?
    } else {
        string
    };
    let mut name = [0; MAP_PAGE.len()];
    read_memory(text, &mut name).then_some(name == MAP_PAGE)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A state laid out as the menu's, which names a page.
    pub(in crate::car_pictures) struct State {
        words: Vec<usize>,
        /// Kept since the state points to it, and it may point to the text.
        _string: Box<[usize; 4]>,
        _text: String,
    }

    impl State {
        /// The name stands in the string itself where that has no room of its
        /// own elsewhere.
        pub(in crate::car_pictures) fn new(page: &str, elsewhere: bool) -> State {
            let text = page.to_owned();
            let mut string = Box::new([0, 0, page.len(), if elsewhere { 31 } else { 15 }]);
            if elsewhere {
                string[0] = text.as_ptr().addr();
            } else {
                for (index, byte) in page.bytes().enumerate() {
                    string[index / 8] |= usize::from(byte) << (8 * (index % 8));
                }
            }
            let mut words = vec![0; layout::STATE_MENU / 8 + 1];
            words[layout::STATE_MENU / 8] = string.as_ptr().addr();
            State {
                words,
                _string: string,
                _text: text,
            }
        }

        pub(in crate::car_pictures) fn at(&self) -> usize {
            self.words.as_ptr().addr()
        }
    }

    #[test]
    fn only_the_map_s_own_page_is_the_map() {
        // as the pages name themselves in the game's own log
        for (page, wanted) in [
            ("freeroam-map", true),
            ("pause", false),
            ("main", false),
            ("garage", false),
            ("freeroam", false),
            ("singleplayer", false),
            ("", false),
        ] {
            for elsewhere in [false, true] {
                let state = State::new(page, elsewhere);
                assert_eq!(names_the_map(state.at()), Some(wanted), "{page}");
            }
        }
        let longer = State::new("garage-freeroam-map", true);
        assert_eq!(names_the_map(longer.at()), Some(false));
        for nowhere in [0, 8, usize::MAX] {
            assert_eq!(names_the_map(nowhere), None);
        }
    }
}
