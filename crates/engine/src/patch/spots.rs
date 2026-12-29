//! The shapes the places a fix changes come in. A call of the game's, a jump
//! on the way to one of its functions, and a few instructions that give way
//! to a call. Each knows its own bytes, for the check before anything is
//! changed, and how it is sent to the mod.

use super::{Cave, Image, PatchError, call_instead, code, jump_instead, redirect_call};

/// A call in the exe, with the bytes that set up its arguments.
#[derive(Clone, Copy, Debug)]
pub struct CallSpot {
    /// Where the run of bytes starts.
    pub run: usize,
    pub bytes: &'static [u8],
    /// Where the call starts in the run.
    pub call_at: usize,
    /// The thunk the call goes to.
    pub thunk: usize,
}

impl CallSpot {
    /// Where its bytes stand and which they are, as `Image::check` takes them.
    pub fn place(&self) -> (usize, &'static [u8]) {
        (self.run, self.bytes)
    }

    /// Where the call among its bytes goes, which is `thunk` in a spot typed
    /// in right.
    pub fn goes_to(&self) -> Option<usize> {
        let call = self.bytes.get(self.call_at..)?.first_chunk()?;
        code::call_target(self.run.checked_add(self.call_at)?, call)
    }

    /// Points the call at `target`, which lies within its reach.
    pub fn go_to(&self, image: Image, target: usize) -> Result<(), PatchError> {
        let call = self.run.checked_add(self.call_at);
        redirect_call(
            image,
            call.ok_or(PatchError::OutOfReach)?,
            self.thunk,
            target,
        )
    }

    /// Points the call at a function of the mod's.
    pub fn go_to_ours(&self, image: Image, ours: usize) -> Result<(), PatchError> {
        self.go_to(image, Cave::to(image, ours)?.address())
    }
}

/// A jump on the way to a function, and the function's first bytes.
#[derive(Clone, Copy, Debug)]
pub struct Thunk {
    pub at: usize,
    pub jump: [u8; 5],
    pub function: usize,
    pub bytes: &'static [u8],
}

impl Thunk {
    /// Where the bytes of both stand and which they are, as `Image::check`
    /// takes them.
    pub fn places(&self) -> [(usize, &[u8]); 2] {
        [(self.at, &self.jump), (self.function, self.bytes)]
    }

    /// Where its jump goes, which is `function` in one typed in right.
    pub fn goes_to(&self) -> Option<usize> {
        code::jump_target(self.at, &self.jump)
    }

    /// Points the jump at a function of the mod's.
    pub fn go_to_ours(&self, image: Image, ours: usize) -> Result<(), PatchError> {
        jump_instead(image, self.at, &self.jump, Cave::to(image, ours)?.address())
    }
}

/// A run of the game's code of which a few instructions, whole ones, give
/// way to a call.
#[derive(Clone, Copy, Debug)]
pub struct CodeSpot {
    /// Where the run of bytes starts.
    pub run: usize,
    pub bytes: &'static [u8],
    /// Where the instructions start in the run, and how many bytes they are.
    pub at: usize,
    pub len: usize,
}

impl CodeSpot {
    /// Where its bytes stand and which they are, as `Image::check` takes them.
    pub fn place(&self) -> (usize, &'static [u8]) {
        (self.run, self.bytes)
    }

    /// The instructions that give way.
    pub fn own(&self) -> Option<&'static [u8]> {
        self.bytes.get(self.at..)?.get(..self.len)
    }

    /// Puts a call to `target`, which lies within its reach, in their place.
    pub fn call_instead(&self, image: Image, target: usize) -> Result<(), PatchError> {
        let at = self.run.checked_add(self.at);
        let (Some(at), Some(own)) = (at, self.own()) else {
            return Err(PatchError::OutOfReach);
        };
        call_instead(image, at, own, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slot loop's call of 0.10.1, with the two loads before it.
    const CALL: CallSpot = CallSpot {
        run: 0x1E8_2BC5,
        bytes: &[
            0x48, 0x8B, 0x45, 0x58, 0x48, 0x8B, 0x48, 0x08, 0xE8, 0x64, 0xD7, 0x2F, 0xFE,
        ],
        call_at: 8,
        thunk: 0x18_0336,
    };

    #[test]
    fn a_call_goes_where_its_bytes_say() {
        assert_eq!(CALL.goes_to(), Some(CALL.thunk));
        assert_eq!(CallSpot { call_at: 7, ..CALL }.goes_to(), None);
        assert_eq!(CallSpot { call_at: 9, ..CALL }.goes_to(), None);
        assert_eq!(CALL.place(), (0x1E8_2BC5, CALL.bytes));
    }

    #[test]
    fn a_thunk_goes_where_its_jump_says() {
        let thunk = Thunk {
            at: 0x1E8_2BCD,
            jump: [0xE9, 0x64, 0xD7, 0x2F, 0xFE],
            function: 0x18_0336,
            bytes: &[0xC3],
        };
        assert_eq!(thunk.goes_to(), Some(thunk.function));
        assert_eq!(
            thunk.places(),
            [
                (0x1E8_2BCD, &[0xE9, 0x64, 0xD7, 0x2F, 0xFE][..]),
                (0x18_0336, &[0xC3][..]),
            ]
        );
    }

    #[test]
    fn what_gives_way_is_cut_out_of_the_run() {
        let spot = CodeSpot {
            run: 0x1000,
            bytes: &[1, 2, 3, 4, 5, 6, 7, 8],
            at: 2,
            len: 5,
        };
        assert_eq!(spot.own(), Some(&[3, 4, 5, 6, 7][..]));
        assert_eq!(CodeSpot { len: 7, ..spot }.own(), None);
        assert_eq!(CodeSpot { at: 9, ..spot }.own(), None);
        assert_eq!(spot.place(), (0x1000, spot.bytes));
    }

    #[test]
    fn an_exe_that_is_none_of_the_game_s_keeps_its_bytes() {
        let image = Image::main().unwrap();
        let left_alone = |result| matches!(result, Err(PatchError::BytesDiffer { .. }));
        let header = CallSpot { run: 0, ..CALL };
        assert!(left_alone(header.go_to_ours(image, 0x1000)));
        let thunk = Thunk {
            at: 0,
            jump: [0xE9, 0, 0, 0, 0],
            function: 5,
            bytes: &[],
        };
        assert!(left_alone(thunk.go_to_ours(image, 0x1000)));
        let spot = CodeSpot {
            run: 0,
            bytes: &[0; 8],
            at: 0,
            len: 5,
        };
        let near = image.address(0x1000).unwrap();
        assert!(left_alone(spot.call_instead(image, near)));
    }
}
