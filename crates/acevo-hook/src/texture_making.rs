//! How large the game makes a texture, at each known build's own spot. Every
//! texture of its files goes through one function, which reads the size, the
//! levels and where their tiles lie from a description beside the data. Here
//! a feature may leave out the finest levels of a picture nobody draws that
//! large. The game's function then gets a copy of the description that begins
//! at a coarser level, and makes and loads the texture as it does any other.
//! The game's own description is never written to, since it may be used again.

use std::ptr;
use std::slice;
use std::sync::OnceLock;

use acevo_sys::game::texture_making::{TextureMaking, layout};
use acevo_sys::game::{self};

use crate::guard::guard;
use crate::pass_draws::take_over;
use crate::patch::{Image, PatchError};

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

/// What a feature is asked and told, on any of the game's loading threads, so
/// it answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// How many of a picture's finest levels are left out. Only pictures with
    /// one face and levels in tiles are asked about.
    pub leave_out: fn(&Picture<'_>) -> u32,
    /// The picture is made without so many.
    pub left_out: fn(&Picture<'_>, levels: u32),
}

struct Installed {
    make: Make,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why every texture is made as its file says.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} makes its textures")]
    NotOnThisBuild(&'static str),
    #[error("the making of textures is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` say how large a texture
/// is made.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let making = build
        .texture_making
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, making)?;
    let make = image
        .address(making.make.function)
        .ok_or(PatchError::OutOfReach)?;
    let installed = Installed {
        // SAFETY: the start of the game's function, whose bytes checked above and those of its callers show these seven values and the texture it answers.
        make: unsafe { std::mem::transmute::<usize, Make>(make) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Make = on_make;
    take_over(image, &making.make, ours as usize)?;
    Ok(())
}

/// Checks every byte the mod changes or goes by.
fn check(image: Image, making: &TextureMaking) -> Result<(), PatchError> {
    image.check(&[
        (making.make.at, &making.make.jump),
        (making.make.function, making.make.bytes),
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
    let Some(installed) = INSTALLED.get() else {
        return texture;
    };
    let mut smaller = guard(None, || {
        // SAFETY: the game's own name and description, which its function is about to read at the same places.
        unsafe { smaller(named, description, installed.policy) }
    });
    let handed = smaller
        .as_mut()
        .map_or(description, Description::settle_and_address);
    // SAFETY: the game's own function with the arguments the game passed, or in the description's place a copy that outlives the call, and the function only reads it and keeps copies.
    unsafe { (installed.make)(texture, named, handed, a4, a5, a6, a7) }
}

/// A copy of one of the game's descriptions, and of where its tiles lie, laid
/// out as the game's own.
#[repr(C, align(8))]
struct Description {
    head: [u8; layout::DESCRIPTION_BYTES],
    tiles: [u8; layout::TILES_BYTES],
}

impl Description {
    /// Points the copy at its own tiles, and answers its address, both true
    /// for as long as it stays where it is.
    fn settle_and_address(&mut self) -> usize {
        let tiles = (&raw const self.tiles).expose_provenance();
        put(&mut self.head, layout::TILES, &tiles.to_le_bytes());
        (&raw const self.head).expose_provenance()
    }
}

/// The description at `address` without the levels the feature leaves out, or
/// nothing where it stays as it is.
///
/// # Safety
/// The game is about to make a texture by this name and description.
unsafe fn smaller(named: usize, address: usize, policy: Policy) -> Option<Description> {
    // SAFETY: a description of the game's own is this large, and a copy of its bytes is nothing but bytes.
    let head = unsafe {
        ptr::with_exposed_provenance::<[u8; layout::DESCRIPTION_BYTES]>(address).read_unaligned()
    };
    let plain = head.get(layout::IS_TILED) == Some(&1)
        && head.get(layout::IS_CUBE) == Some(&0)
        && head.get(layout::IS_VOLUME) == Some(&0)
        && number(&head, layout::PICTURES)? == 1;
    let own_tiles = pointer(&head, layout::TILES)?;
    if !plain || own_tiles == 0 {
        return None;
    }
    let picture = Picture {
        // SAFETY: the name is the game's own, as the caller says.
        name: unsafe { name(named) }?,
        width: number(&head, layout::WIDTH)?,
        height: number(&head, layout::HEIGHT)?,
        levels: number(&head, layout::LEVELS)?,
    };
    let out = (policy.leave_out)(&picture);
    if out == 0 {
        return None;
    }
    // at least the coarsest is left
    let levels = picture.levels.checked_sub(out).filter(|&left| left > 0)?;
    // SAFETY: a description of a texture in tiles points at where they lie, which is this large.
    let mut tiles = unsafe {
        ptr::with_exposed_provenance::<[u8; layout::TILES_BYTES]>(own_tiles).read_unaligned()
    };
    // the rows go by the tile in the file, whose numbers stay as they are
    for list in [layout::FIRST_TILES, layout::TILE_COUNTS] {
        if number(&tiles, list + layout::LIST_LENGTH)? != picture.levels {
            return None;
        }
        let numbers = pointer(&tiles, list + layout::LIST_NUMBERS)?;
        let skipped = usize::try_from(out).ok()?.checked_mul(size_of::<u32>())?;
        let numbers = numbers.checked_add(skipped)?;
        put(
            &mut tiles,
            list + layout::LIST_LENGTH,
            &levels.to_le_bytes(),
        );
        put(
            &mut tiles,
            list + layout::LIST_NUMBERS,
            &numbers.to_le_bytes(),
        );
    }
    let mut head = head;
    let size = |whole: u32| whole.checked_shr(out).unwrap_or(0).max(1);
    for (at, value) in [
        (layout::WIDTH, size(picture.width)),
        (layout::HEIGHT, size(picture.height)),
        (layout::LEVELS, levels),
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
    let length = word(layout::NAME_LENGTH)?;
    if length == 0 || length > LONGEST {
        return None;
    }
    let letters = if word(layout::NAME_ROOM)? > layout::NAME_IN_PLACE {
        word(layout::NAME)?
    } else {
        named.checked_add(layout::NAME)?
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
        let head = bytes(description, layout::DESCRIPTION_BYTES);
        let at = pointer(&head, layout::TILES).unwrap();
        let list = |list: usize| {
            if at == 0 {
                return Vec::new();
            }
            let tiles = bytes(at, layout::TILES_BYTES);
            let length = number(&tiles, list + layout::LIST_LENGTH).unwrap();
            let numbers = pointer(&tiles, list + layout::LIST_NUMBERS).unwrap();
            bytes(numbers, usize::try_from(length).unwrap() * 4)
                .as_chunks()
                .0
                .iter()
                .map(|&number| u32::from_le_bytes(number))
                .collect()
        };
        READ.lock().unwrap().push(Read {
            size: [layout::WIDTH, layout::HEIGHT].map(|at| number(&head, at).unwrap()),
            levels: number(&head, layout::LEVELS).unwrap(),
            first_tiles: list(layout::FIRST_TILES),
            tile_counts: list(layout::TILE_COUNTS),
            rows: list(layout::TILE_ROWS),
        });
        texture
    }

    /// Leaves out as many levels as the name has letters behind its first,
    /// and fails on one name.
    fn leave_out(picture: &Picture<'_>) -> u32 {
        let name = String::from_utf16(picture.name).unwrap();
        assert_ne!(name, "fails", "the mod's own work failed");
        u32::try_from(picture.name.len() - 1).unwrap()
    }

    fn left_out(picture: &Picture<'_>, levels: u32) {
        let name = String::from_utf16(picture.name).unwrap();
        LEFT_OUT.lock().unwrap().push((name, picture.width, levels));
    }

    const POLICY: Policy = Policy {
        leave_out,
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
        let mut tiles = vec![0_u8; layout::TILES_BYTES];
        for (list, numbers) in [layout::FIRST_TILES, layout::TILE_COUNTS, layout::TILE_ROWS]
            .into_iter()
            .zip(&lists)
        {
            let length = u32::try_from(numbers.len()).unwrap();
            put(
                &mut tiles,
                list + layout::LIST_LENGTH,
                &length.to_le_bytes(),
            );
            let numbers = numbers.as_ptr().expose_provenance();
            put(
                &mut tiles,
                list + layout::LIST_NUMBERS,
                &numbers.to_le_bytes(),
            );
        }
        let mut head = vec![0_u8; layout::DESCRIPTION_BYTES];
        let at = tiles.as_ptr().expose_provenance();
        put(&mut head, layout::TILES, &at.to_le_bytes());
        for (at, value) in [
            (layout::WIDTH, size[0]),
            (layout::HEIGHT, size[1]),
            (layout::LEVELS, levels),
            (layout::PICTURES, 1),
        ] {
            put(&mut head, at, &value.to_le_bytes());
        }
        head[layout::IS_TILED] = 1;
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
        let mut words = vec![0_usize; layout::NAME_ROOM / 8 + 1];
        words[layout::NAME_LENGTH / 8] = length;
        if length > layout::NAME_IN_PLACE {
            words[layout::NAME / 8] = letters.as_ptr().expose_provenance();
            words[layout::NAME_ROOM / 8] = length;
        } else {
            let mut place = [0_u16; 8];
            place[..letters.len()].copy_from_slice(&letters);
            for (word, four) in words[layout::NAME / 8..]
                .iter_mut()
                .zip(place.as_chunks::<4>().0)
            {
                *word = four
                    .iter()
                    .rev()
                    .fold(0, |word, &letter| word << 16 | usize::from(letter));
            }
            words[layout::NAME_ROOM / 8] = layout::NAME_IN_PLACE;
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
        assert!(
            INSTALLED
                .set(Installed {
                    make,
                    policy: POLICY
                })
                .is_ok()
        );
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
            unsafe { smaller(at, head, QUIET) }.is_some()
        };
        assert!(asked(&made([1_024, 1_024], 11).0));
        let changes: [fn(&mut [u8]); 5] = [
            |head| head[layout::IS_TILED] = 0,
            |head| head[layout::IS_CUBE] = 1,
            |head| head[layout::IS_VOLUME] = 1,
            |head| head[layout::PICTURES] = 2,
            |head| put(head, layout::TILES, &[0; 8]),
        ];
        for (number, change) in changes.into_iter().enumerate() {
            let (mut other, _) = made([1_024, 1_024], 11);
            change(&mut other.head);
            assert!(!asked(&other), "{number}");
        }

        // and so does one whose lists are not one number for each level
        for list in [layout::FIRST_TILES, layout::TILE_COUNTS] {
            let (mut other, _) = made([1_024, 1_024], 11);
            put(&mut other.tiles, list, &10_u32.to_le_bytes());
            assert!(!asked(&other), "{list}");
        }
    }

    #[test]
    fn a_game_nobody_knows_makes_its_textures_itself() {
        // the test's own program is none of the game's builds
        let making = game::V0_10_2.texture_making.as_ref().unwrap();
        assert!(matches!(
            check(Image::main().unwrap(), making),
            Err(PatchError::BytesDiffer { rva }) if rva == making.make.at
        ));
    }
}
