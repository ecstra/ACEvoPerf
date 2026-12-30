//! How large the game makes a texture, at each known build's own spot. Every
//! texture of its files goes through one function, which reads the size, the
//! levels and where their tiles lie from a description beside the data. Here
//! a feature may leave out the finest levels of a picture nobody draws that
//! large, or the coarsest of one the game would show too coarse. The game's
//! function then gets a copy of the description with the levels between, and
//! makes and loads the texture as it does any other. The game's own
//! description is never written to, since it may be used again.

#![expect(
    unsafe_code,
    reason = "the hook these fixes have in the game, and the functions of the game behind it"
)]

pub mod places;

use std::ptr;
use std::slice;
use std::sync::OnceLock;

use engine::guard::guard;
use engine::patch::{Image, PatchError};
use game::{Unknown, running};

use self::places::Places;

/// Makes a texture in the room at `texture`, which it answers. The mod hands
/// all but the description on as it came. It may throw, and an exception of
/// its own passes through the mod's frame to the game's handler.
type Make = unsafe extern "system-unwind" fn(
    texture: usize,
    named: usize,
    description: usize,
    rest: usize,
    rest: usize,
    rest: usize,
    rest: usize,
) -> usize;

/// The most letters a name is read for.
const LONGEST: usize = 1_024;

/// A picture as its file describes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture<'a> {
    /// The path of its file, in letters of 16 bits.
    pub name: &'a [u16],
    pub width: u32,
    pub height: u32,
    pub levels: u32,
}

/// How many levels a picture is made without.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cut {
    pub finest: u32,
    pub coarsest: u32,
}

/// What a feature is asked and told, on any of the game's loading threads, so
/// it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// Which levels of a picture are left out. Only pictures with one face and
    /// levels in tiles are asked about.
    pub leave_out: fn(&Picture<'_>) -> Cut,
    /// The picture is made without these.
    pub left_out: fn(&Picture<'_>, Cut),
}

/// The game's own function, set before any call reaches the mod.
static MAKE: OnceLock<Make> = OnceLock::new();

/// One for each fix that has a say. Of two that leave levels out of the same
/// picture the first counts.
static POLICIES: [OnceLock<Policy>; 2] = [OnceLock::new(), OnceLock::new()];

/// Why every texture is made as its file says.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} makes its textures")]
    NotOnThisBuild(&'static str),
    #[error("the making of textures is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Has `policy` say how large a texture is made. The first fix to ask puts
/// the hook in.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes the hook checks
    if MAKE.get().is_none() {
        stand_in()?;
    }
    if POLICIES.iter().any(|place| place.set(policy).is_ok()) {
        Ok(())
    } else {
        Err(InstallError::AlreadyInstalled)
    }
}

/// Checks the build and every byte, then stands before the game's function.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
fn stand_in() -> Result<(), InstallError> {
    let (image, version) = running()?;
    let making = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    check(image, making)?;
    let make = image.at(making.make.function)?;
    // SAFETY: the start of the game's function, whose bytes checked above and those of its callers show these seven values and the texture it answers.
    let make = unsafe { std::mem::transmute::<usize, Make>(make) };
    if MAKE.set(make).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Make = on_make;
    making.make.go_to_ours(image, ours as usize)?;
    Ok(())
}

/// Checks every byte the mod changes or goes by.
fn check(image: Image, making: &Places) -> Result<(), PatchError> {
    let [jump, function] = making.make.places();
    image.check(&[
        jump,
        function,
        making.name,
        making.tiles,
        making.sizes,
        making.lists,
        making.list,
        making.kind,
    ])
}

/// A loading thread makes a texture.
unsafe extern "system-unwind" fn on_make(
    texture: usize,
    named: usize,
    description: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
) -> usize {
    let Some(make) = MAKE.get() else {
        return texture;
    };
    let mut cut = guard(None, || {
        let mut policies = POLICIES.iter().filter_map(OnceLock::get);
        policies.find_map(|&policy| {
            // SAFETY: the game's own name and description, which its function is about to read at the same places.
            unsafe { cut(named, description, policy) }
        })
    });
    let handed = cut
        .as_mut()
        .map_or(description, Description::settle_and_address);
    // SAFETY: the game's own function with the arguments the game passed, or in the description's place a copy that outlives the call, and the function only reads it and keeps copies.
    unsafe { make(texture, named, handed, a4, a5, a6, a7) }
}

/// A copy of one of the game's descriptions, and of where its tiles lie, laid
/// out as the game's own.
#[repr(C, align(8))]
struct Description {
    head: [u8; places::DESCRIPTION_BYTES],
    tiles: [u8; places::TILES_BYTES],
}

impl Description {
    /// Points the copy at its own tiles, and answers its address, both true
    /// for as long as it stays where it is.
    fn settle_and_address(&mut self) -> usize {
        let tiles = (&raw const self.tiles).expose_provenance();
        put(&mut self.head, places::TILES, &tiles.to_le_bytes());
        (&raw const self.head).expose_provenance()
    }
}

/// The description at `address` without the levels the feature leaves out, or
/// nothing where it stays as it is.
///
/// # Safety
/// The game is about to make a texture by this name and description.
unsafe fn cut(named: usize, address: usize, policy: Policy) -> Option<Description> {
    // SAFETY: a description of the game's own is this large, and a copy of its bytes is nothing but bytes.
    let head = unsafe {
        ptr::with_exposed_provenance::<[u8; places::DESCRIPTION_BYTES]>(address).read_unaligned()
    };
    let plain = head.get(places::IS_TILED) == Some(&1)
        && head.get(places::IS_CUBE) == Some(&0)
        && head.get(places::IS_VOLUME) == Some(&0)
        && number(&head, places::PICTURES)? == 1;
    let own_tiles = pointer(&head, places::TILES)?;
    if !plain || own_tiles == 0 {
        return None;
    }
    let picture = Picture {
        // SAFETY: the name is the game's own, as the caller says.
        name: unsafe { name(named) }?,
        width: number(&head, places::WIDTH)?,
        height: number(&head, places::HEIGHT)?,
        levels: number(&head, places::LEVELS)?,
    };
    let out = (policy.leave_out)(&picture);
    if out == Cut::default() {
        return None;
    }
    // at least one is left
    let levels = picture.levels.checked_sub(out.finest)?;
    let levels = levels.checked_sub(out.coarsest).filter(|&left| left > 0)?;
    // SAFETY: a description of a texture in tiles points at where they lie, which is this large.
    let mut tiles = unsafe {
        ptr::with_exposed_provenance::<[u8; places::TILES_BYTES]>(own_tiles).read_unaligned()
    };
    // the rows go by the tile in the file, whose numbers stay as they are
    for list in [places::FIRST_TILES, places::TILE_COUNTS] {
        // #[gamma::skip(reason = "the length stands at the list's very start, so taking its place off is the same as adding it")]
        let length = list + places::LIST_LENGTH;
        if number(&tiles, length)? != picture.levels {
            return None;
        }
        let numbers = pointer(&tiles, list + places::LIST_NUMBERS)?;
        let skipped = usize::try_from(out.finest).ok()?;
        let skipped = skipped.checked_mul(size_of::<u32>())?;
        let numbers = numbers.checked_add(skipped)?;
        put(&mut tiles, length, &levels.to_le_bytes());
        put(
            &mut tiles,
            list + places::LIST_NUMBERS,
            &numbers.to_le_bytes(),
        );
    }
    let mut head = head;
    let size = |whole: u32| whole.checked_shr(out.finest).unwrap_or(0).max(1);
    for (at, value) in [
        (places::WIDTH, size(picture.width)),
        (places::HEIGHT, size(picture.height)),
        (places::LEVELS, levels),
    ] {
        put(&mut head, at, &value.to_le_bytes());
    }
    (policy.left_out)(&picture, out);
    Some(Description { head, tiles })
}

/// The path in what names a texture, or nothing where it has none or one too
/// long to be one.
///
/// # Safety
/// `named` is what the game names a texture by, which stays as it is for as
/// long as the letters are used.
unsafe fn name<'a>(named: usize) -> Option<&'a [u16]> {
    let word = |at: usize| {
        let word = ptr::with_exposed_provenance::<usize>(named.checked_add(at)?);
        // SAFETY: a name of the game's has these words, as the caller says.
        Some(unsafe { word.read() })
    };
    let length = word(places::NAME_LENGTH)?;
    if length == 0 || length > LONGEST {
        return None;
    }
    let letters = if word(places::NAME_ROOM)? > places::NAME_IN_PLACE {
        word(places::NAME)?
    } else {
        named.checked_add(places::NAME)?
    };
    if letters == 0 {
        return None;
    }
    // SAFETY: the string's own letters, as many as it says it has.
    Some(unsafe { slice::from_raw_parts(ptr::with_exposed_provenance(letters), length) })
}

/// A whole number of 32 bits in a copy of the game's.
fn number(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..)?.first_chunk()?;
    Some(u32::from_le_bytes(*bytes))
}

/// A pointer in a copy of the game's.
fn pointer(bytes: &[u8], at: usize) -> Option<usize> {
    let bytes = bytes.get(at..)?.first_chunk()?;
    Some(usize::from_le_bytes(*bytes))
}

/// Puts a value into a copy of the game's.
fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    let place = at
        .checked_add(value.len())
        .and_then(|end| bytes.get_mut(at..end));
    if let Some(place) = place {
        place.copy_from_slice(value);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use base::game_build::Version;

    use super::*;

    /// What the game's function reads from a description.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Read {
        size: [u32; 2],
        levels: u32,
        first_tiles: Vec<u32>,
        tile_counts: Vec<u32>,
        rows: Vec<u32>,
    }

    static READ: Mutex<Vec<Read>> = Mutex::new(Vec::new());
    static LEFT_OUT: Mutex<Vec<(String, u32, u32)>> = Mutex::new(Vec::new());

    /// The texture's room and the four values the mod hands on.
    const TEXTURE: usize = 0x5000;
    const REST: [usize; 4] = [6, 7, 0xFFFF_FFFF_FFFF_FF01, 9];

    fn bytes(at: usize, length: usize) -> Vec<u8> {
        // SAFETY: the test hands over descriptions of its own, which outlive the call.
        unsafe { slice::from_raw_parts(ptr::with_exposed_provenance(at), length) }.to_vec()
    }

    /// Stands in for the game's function and reads what it does.
    unsafe extern "system-unwind" fn make(
        texture: usize,
        _named: usize,
        description: usize,
        a4: usize,
        a5: usize,
        a6: usize,
        a7: usize,
    ) -> usize {
        assert_eq!([a4, a5, a6, a7], REST);
        let head = bytes(description, places::DESCRIPTION_BYTES);
        let at = pointer(&head, places::TILES).unwrap();
        let list = |list: usize| {
            if at == 0 {
                return Vec::new();
            }
            let tiles = bytes(at, places::TILES_BYTES);
            let length = number(&tiles, list + places::LIST_LENGTH).unwrap();
            let numbers = pointer(&tiles, list + places::LIST_NUMBERS).unwrap();
            bytes(numbers, usize::try_from(length).unwrap() * 4)
                .as_chunks()
                .0
                .iter()
                .map(|&number| u32::from_le_bytes(number))
                .collect()
        };
        READ.lock().unwrap().push(Read {
            size: [places::WIDTH, places::HEIGHT].map(|at| number(&head, at).unwrap()),
            levels: number(&head, places::LEVELS).unwrap(),
            first_tiles: list(places::FIRST_TILES),
            tile_counts: list(places::TILE_COUNTS),
            rows: list(places::TILE_ROWS),
        });
        texture
    }

    /// Leaves out as many levels as the name has letters behind its first,
    /// and fails on one name.
    fn leave_out(picture: &Picture<'_>) -> Cut {
        let name = String::from_utf16(picture.name).unwrap();
        assert_ne!(name, "fails", "the mod's own work failed");
        Cut {
            finest: u32::try_from(picture.name.len() - 1).unwrap(),
            coarsest: 0,
        }
    }

    fn left_out(picture: &Picture<'_>, cut: Cut) {
        let name = String::from_utf16(picture.name).unwrap();
        let levels = cut.finest + 100 * cut.coarsest;
        LEFT_OUT.lock().unwrap().push((name, picture.width, levels));
    }

    const POLICY: Policy = Policy {
        leave_out,
        left_out,
    };

    /// Another fix, which has its say on two names of one letter, and on one
    /// the first cuts already.
    const OTHER: Policy = Policy {
        leave_out: |picture| {
            let (finest, coarsest) = match picture.name {
                [0x76] => (0, picture.levels - 1),
                [0x77] => (1, 2),
                [0x61, 0x62, 0x63] => (5, 5),
                _ => (0, 0),
            };
            Cut { finest, coarsest }
        },
        left_out,
    };

    /// The same, and nobody is told.
    const QUIET: Policy = Policy {
        leave_out,
        left_out: |_, _| (),
    };

    /// A description of the test's own, laid out as the game's.
    struct Made {
        head: Vec<u8>,
        tiles: Vec<u8>,
        /// What the tiles' lists point at.
        _numbers: [Vec<u32>; 3],
    }

    /// A picture of so many levels, the coarsest of which are 1 texel large
    /// where there are more than it takes.
    fn made(size: [u32; 2], levels: u32) -> (Made, Read) {
        let mut first = 0;
        let mut lists = [Vec::new(), Vec::new(), Vec::new()];
        for level in 0..levels {
            let across = |whole: u32| whole.checked_shr(level).unwrap_or(0).max(1).div_ceil(128);
            let count = across(size[0]) * across(size[1]);
            lists[0].push(first);
            lists[1].push(count);
            lists[2].extend((0..count).map(|_| 512));
            first += count;
        }
        let read = Read {
            size,
            levels,
            first_tiles: lists[0].clone(),
            tile_counts: lists[1].clone(),
            rows: lists[2].clone(),
        };
        let mut tiles = vec![0_u8; places::TILES_BYTES];
        for (list, numbers) in [places::FIRST_TILES, places::TILE_COUNTS, places::TILE_ROWS]
            .into_iter()
            .zip(&lists)
        {
            let length = u32::try_from(numbers.len()).unwrap();
            put(
                &mut tiles,
                list + places::LIST_LENGTH,
                &length.to_le_bytes(),
            );
            let numbers = numbers.as_ptr().expose_provenance();
            put(
                &mut tiles,
                list + places::LIST_NUMBERS,
                &numbers.to_le_bytes(),
            );
        }
        let mut head = vec![0_u8; places::DESCRIPTION_BYTES];
        let at = tiles.as_ptr().expose_provenance();
        put(&mut head, places::TILES, &at.to_le_bytes());
        for (at, value) in [
            (places::WIDTH, size[0]),
            (places::HEIGHT, size[1]),
            (places::LEVELS, levels),
            (places::PICTURES, 1),
        ] {
            put(&mut head, at, &value.to_le_bytes());
        }
        head[places::IS_TILED] = 1;
        let made = Made {
            head,
            tiles,
            _numbers: lists,
        };
        (made, read)
    }

    /// What names a texture, with its letters in place where they fit.
    fn named(name: &str) -> (Vec<usize>, Vec<u16>) {
        let letters: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let length = letters.len() - 1;
        let mut words = vec![0_usize; places::NAME_ROOM / 8 + 1];
        words[places::NAME_LENGTH / 8] = length;
        if length > places::NAME_IN_PLACE {
            words[places::NAME / 8] = letters.as_ptr().expose_provenance();
            words[places::NAME_ROOM / 8] = length;
        } else {
            let mut place = [0_u16; 8];
            place[..letters.len()].copy_from_slice(&letters);
            for (word, four) in words[places::NAME / 8..]
                .iter_mut()
                .zip(place.as_chunks::<4>().0)
            {
                *word = four
                    .iter()
                    .rev()
                    .fold(0, |word, &letter| word << 16 | usize::from(letter));
            }
            words[places::NAME_ROOM / 8] = places::NAME_IN_PLACE;
        }
        (words, letters)
    }

    /// Makes a texture as the game does, and answers what its function read
    /// and what the feature was told.
    fn texture(name: &str, made: &Made) -> (Read, Vec<(String, u32, u32)>) {
        let (named, _letters) = named(name);
        let before = made.head.clone();
        let through: Make = on_make;
        let [a4, a5, a6, a7] = REST;
        // SAFETY: the name and the description are laid out as the game's and outlive the call.
        let texture = unsafe {
            through(
                TEXTURE,
                named.as_ptr().expose_provenance(),
                made.head.as_ptr().expose_provenance(),
                a4,
                a5,
                a6,
                a7,
            )
        };
        assert_eq!(texture, TEXTURE);
        assert_eq!(made.head, before, "the game's own description stays");
        let mut read = std::mem::take(&mut *READ.lock().unwrap());
        assert_eq!(read.len(), 1);
        let told = std::mem::take(&mut *LEFT_OUT.lock().unwrap());
        (read.remove(0), told)
    }

    #[test]
    fn a_texture_begins_at_the_level_the_feature_says() {
        assert!(MAKE.set(make).is_ok());
        for policy in [POLICY, OTHER] {
            assert!(install(policy).is_ok());
        }
        assert!(matches!(
            install(POLICY),
            Err(InstallError::AlreadyInstalled)
        ));

        // a logo's own numbers
        let (logo, whole) = made([1_024, 1_024], 11);
        assert_eq!(whole.first_tiles[..5], [0, 64, 80, 84, 85]);
        let (read, told) = texture("abc", &logo);
        assert_eq!(read.size, [256, 256]);
        assert_eq!(read.levels, 9);
        assert_eq!(read.first_tiles, [80, 84, 85, 86, 87, 88, 89, 90, 91]);
        assert_eq!(read.tile_counts, [4, 1, 1, 1, 1, 1, 1, 1, 1]);
        assert_eq!(read.rows, whole.rows);
        assert_eq!(told, [("abc".to_owned(), 1_024, 2)]);
        // the same one again, since the game's description is as it was
        assert_eq!(texture("abc", &logo).0, read);

        // the finest level of a video alone, as large as it was
        let (video, all) = made([2_048, 2_048], 3);
        let (read, told) = texture("v", &video);
        assert_eq!((read.size, read.levels), ([2_048, 2_048], 1));
        assert_eq!(read.first_tiles, all.first_tiles[..1]);
        assert_eq!(read.tile_counts, all.tile_counts[..1]);
        assert_eq!(read.rows, all.rows);
        assert_eq!(told, [("v".to_owned(), 2_048, 200)]);
        // some from both ends, and more from both than there are
        let (read, told) = texture("w", &logo);
        assert_eq!((read.size, read.levels), ([512, 512], 8));
        assert_eq!(read.first_tiles, [64, 80, 84, 85, 86, 87, 88, 89]);
        assert_eq!(told, [("w".to_owned(), 1_024, 201)]);
        assert_eq!(texture("w", &video), (all, Vec::new()));

        // none left out, and a side that cannot get any smaller
        assert_eq!(texture("a", &logo), (whole, Vec::new()));
        let (strip, _) = made([512, 2], 10);
        let (read, told) = texture("letters", &strip);
        assert_eq!((read.size, read.levels), ([8, 1], 4));
        assert_eq!(told, [("letters".to_owned(), 512, 6)]);
        // a name too long to lie in place, and all levels but the last
        let (small, _) = made([256, 128], 9);
        let (read, told) = texture("ninechars", &small);
        assert_eq!((read.size, read.levels), ([1, 1], 1));
        assert_eq!(told, [("ninechars".to_owned(), 256, 8)]);

        // where more would go than there are, where the mod's own work fails, and where there is no name
        for name in ["ten-letters", "fails", ""] {
            let (small, whole) = made([256, 128], 9);
            assert_eq!(texture(name, &small), (whole, Vec::new()), "{name}");
        }
        let (small, whole) = made([256, 128], 9);
        assert_eq!(texture("ten-letter", &small), (whole, Vec::new()));
        let (large, whole) = made([1, 1], 2_000);
        assert_eq!(texture(&"a".repeat(LONGEST), &large).0.levels, 977);
        assert_eq!(
            texture(&"a".repeat(LONGEST + 1), &large),
            (whole, Vec::new())
        );
    }

    #[test]
    fn a_texture_that_is_no_plain_picture_in_tiles_stays_whole() {
        let asked = |other: &Made| {
            let named = named("abc");
            let at = named.0.as_ptr().expose_provenance();
            let head = other.head.as_ptr().expose_provenance();
            // SAFETY: the name and the description are laid out as the game's and outlive the call.
            unsafe { cut(at, head, QUIET) }.is_some()
        };
        assert!(asked(&made([1_024, 1_024], 11).0));
        let changes: [fn(&mut [u8]); 5] = [
            |head| head[places::IS_TILED] = 0,
            |head| head[places::IS_CUBE] = 1,
            |head| head[places::IS_VOLUME] = 1,
            |head| head[places::PICTURES] = 2,
            |head| put(head, places::TILES, &[0; 8]),
        ];
        for (number, change) in changes.into_iter().enumerate() {
            let (mut other, _) = made([1_024, 1_024], 11);
            change(&mut other.head);
            assert!(!asked(&other), "{number}");
        }

        // and so does one whose lists are not one number for each level
        for list in [places::FIRST_TILES, places::TILE_COUNTS] {
            let (mut other, _) = made([1_024, 1_024], 11);
            put(&mut other.tiles, list, &10_u32.to_le_bytes());
            assert!(!asked(&other), "{list}");
        }
    }

    #[test]
    fn a_game_nobody_knows_makes_its_textures_itself() {
        // the test's own program is none of the game's builds
        let making = Places::of(Version::V0_10_2).unwrap();
        assert!(matches!(
            check(Image::main().unwrap(), making),
            Err(PatchError::BytesDiffer { rva }) if rva == making.make.at
        ));
    }
}
