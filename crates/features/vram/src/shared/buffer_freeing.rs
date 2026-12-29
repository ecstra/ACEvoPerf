//! One look at the game's function that frees a buffer of the card. The
//! models' pieces put a jump at its start and the old memory changes the calls
//! to it, in any order and each with or without the other. So whoever comes
//! first looks at all of it, before anything there is changed, and the other
//! goes by what the first one saw.

pub mod places;

use std::sync::OnceLock;

use engine::patch::{Image, PatchError};

use self::places::Places;

/// Whether the function was the one the mod knows as it was first looked at.
static KNOWN: OnceLock<bool> = OnceLock::new();

/// Fails where the function is not the one the mod knows.
pub fn check(image: Image, freeing: &Places) -> Result<(), PatchError> {
    look(&KNOWN, image, freeing)
}

fn look(known: &OnceLock<bool>, image: Image, freeing: &Places) -> Result<(), PatchError> {
    let is_known = *known.get_or_init(|| {
        image.holds(freeing.function, &freeing.bytes)
            && image.holds(freeing.size, &freeing.size_bytes)
    });
    is_known.then_some(()).ok_or(PatchError::BytesDiffer {
        rva: freeing.function,
    })
}

#[cfg(test)]
mod tests {
    use base::game_build::Version;

    use super::*;

    /// What stands in the test's own program in the function's place.
    static FUNCTION: [u8; 48] = *b"the start of the function, and its size after it";

    /// The function as its bytes in `FUNCTION` say.
    fn freeing(image: Image) -> Places {
        let function = FUNCTION.as_ptr().addr() - image.address(0).unwrap();
        Places {
            function,
            bytes: *FUNCTION.first_chunk().unwrap(),
            first: 5,
            size: function + 40,
            size_bytes: *FUNCTION[40..].first_chunk().unwrap(),
        }
    }

    #[test]
    fn the_first_look_counts_for_both() {
        let image = Image::main().unwrap();
        let theirs = freeing(image);
        let known = OnceLock::new();
        assert!(look(&known, image, &theirs).is_ok());
        // the first one has changed it by now
        let mut changed = freeing(image);
        changed.bytes[0] = 0xE9;
        assert!(look(&known, image, &changed).is_ok());
    }

    #[test]
    fn a_function_that_differs_anywhere_is_known_to_neither() {
        let image = Image::main().unwrap();
        let theirs = freeing(image);
        for other in [
            |freeing: &mut Places| freeing.bytes[0] = 0xE9,
            |freeing: &mut Places| freeing.bytes[27] = 0,
            |freeing: &mut Places| freeing.size_bytes[3] = 0x30,
        ] {
            let mut differs = freeing(image);
            other(&mut differs);
            let known = OnceLock::new();
            for freeing in [&differs, &theirs] {
                assert!(matches!(
                    look(&known, image, freeing),
                    Err(PatchError::BytesDiffer { rva }) if rva == theirs.function
                ));
            }
        }
    }

    #[test]
    fn a_game_nobody_knows_keeps_its_freeing() {
        // the test's own program is none of the game's builds
        let freeing = Places::of(Version::V0_10_2).unwrap();
        assert!(check(Image::main().unwrap(), freeing).is_err());
    }
}
