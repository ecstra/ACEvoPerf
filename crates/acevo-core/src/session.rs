//! When the game's session ends, which its main window going away tells,
//! the one clean moment a DLL gets outside `DllMain`.

/// Whether the game's window was there at the last look.
#[derive(Debug, Default)]
pub struct WindowWatch {
    present: bool,
}

impl WindowWatch {
    /// Takes whether the window is there now, and answers true each time it
    /// has gone since the last look, so a window the game makes again is
    /// watched again.
    pub fn went_away(&mut self, present: bool) -> bool {
        let went = self.present && !present;
        self.present = present;
        went
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_never_seen_never_goes_away() {
        let mut watch = WindowWatch::default();
        assert!(!watch.went_away(false));
        assert!(!watch.went_away(false));
    }

    #[test]
    fn a_window_that_goes_is_told_once_and_again_after_it_comes_back() {
        let mut watch = WindowWatch::default();
        assert!(!watch.went_away(true));
        assert!(!watch.went_away(true));
        assert!(watch.went_away(false));
        assert!(!watch.went_away(false));
        assert!(!watch.went_away(true));
        assert!(watch.went_away(false));
    }
}
