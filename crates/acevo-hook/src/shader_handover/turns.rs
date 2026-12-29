//! Has the game keep the pipelines of its own corner shaders beside the ones
//! made from the mod's, so a development build can have the two take turns in
//! a drive. No player build asks for it.

use std::ptr;
use std::sync::{Mutex, OnceLock, PoisonError};

use acevo_sys::game::corner_shaders::CornerShader;
use acevo_sys::game::pipelines::layout;

use super::{HandoverError, known_build};
use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use crate::process::{read_pointer, read_words, write_memory};

/// Makes the room for the pipeline its answer. It throws where Direct3D
/// refuses, which goes on to the game's caller.
type Make =
    unsafe extern "system-unwind" fn(room: usize, device: usize, description: usize) -> usize;

/// The longest row of parts looked through, in words. A compute shader's takes
/// a tenth of it.
const LONGEST: usize = 64;

/// A shader's place and its length, as a description has them.
type Shader = [u64; 2];

struct Kept {
    make: Make,
    /// Of each of the three the mod's own and the game's.
    shaders: [(Shader, Shader); 3],
}

/// Set before any call reaches the mod.
static KEPT: OnceLock<Kept> = OnceLock::new();

/// Where the game has the pipeline of one of the three, and both to choose
/// from.
#[derive(Clone, Copy)]
struct Pair {
    room: usize,
    ours: usize,
    game: usize,
}

static PAIRS: Mutex<[Option<Pair>; 3]> = Mutex::new([None; 3]);

/// Checks the calls that have the pipelines made, then has each of the game's
/// own made beside the one from `shaders`, which were handed over before.
pub fn keep_the_game_s(shaders: [&'static [u8]; 3]) -> Result<(), HandoverError> {
    let (image, build) = known_build()?;
    let places = build
        .corner_shaders
        .as_ref()
        .ok_or(HandoverError::NotOnThisBuild {
            build: build.name,
            what: "the shaders that shade the corners",
        })?;
    for place in places {
        image.check(&[(place.make.run, place.make.bytes)])?;
    }
    let [shade, keep, enlarge] = places;
    let [first, second, third] = shaders;
    let make = image
        .address(shade.make.thunk)
        .ok_or(PatchError::OutOfReach)?;
    let kept = Kept {
        // SAFETY: the thunk goes to the game's making of a pipeline, and the bytes checked at each call show its three values.
        make: unsafe { std::mem::transmute::<usize, Make>(make) },
        shaders: [
            both(image, shade, first)?,
            both(image, keep, second)?,
            both(image, enlarge, third)?,
        ],
    };
    if KEPT.set(kept).is_err() {
        return Err(HandoverError::AlreadyHanded);
    }
    let ours: [Make; 3] = [on_make::<0>, on_make::<1>, on_make::<2>];
    for (place, ours) in places.iter().zip(ours) {
        let spot = &place.make;
        let cave = Cave::reserve(image, code::JUMP_LEN)?;
        cave.fill(&code::jump(ours as usize))?;
        let call = spot
            .run
            .checked_add(spot.call_at)
            .ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, spot.thunk, cave.address())?;
    }
    Ok(())
}

/// The mod's own shader and the one of the game's it stands in for.
fn both(
    image: Image,
    place: &CornerShader,
    own: &'static [u8],
) -> Result<(Shader, Shader), HandoverError> {
    let handover = &place.handover;
    let at = image
        .address(handover.shader)
        .ok_or(PatchError::OutOfReach)?;
    let [.., l0, l1, l2, l3] = handover.shader_start;
    let length = u32::from_le_bytes([l0, l1, l2, l3]);
    Ok((
        [own.as_ptr().addr() as u64, own.len() as u64],
        [at as u64, u64::from(length)],
    ))
}

/// Puts the game's own shading in place of ours, or ours back.
pub fn rest(rest: bool) {
    let pairs = *PAIRS.lock().unwrap_or_else(PoisonError::into_inner);
    for pair in pairs.into_iter().flatten() {
        // a room that holds neither is no longer the game's
        if read_pointer(pair.room).is_some_and(|now| now == pair.ours || now == pair.game) {
            let now = if rest { pair.game } else { pair.ours };
            write_memory(pair.room, &now.to_le_bytes());
        }
    }
}

/// The game has the pipeline of the shader with this number made.
unsafe extern "system-unwind" fn on_make<const N: usize>(
    room: usize,
    device: usize,
    description: usize,
) -> usize {
    let Some(kept) = KEPT.get() else {
        return room;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    let answer = unsafe { (kept.make)(room, device, description) };
    let Some(&(own, game)) = kept.shaders.get(N) else {
        return answer;
    };
    if !guard(false, || name(description, own, game)) {
        return answer;
    }
    let mut second = 0_usize;
    let beside = (&raw mut second).expose_provenance();
    // SAFETY: the same call again with a room of the mod's own, and the description names the game's own shader, which it was read with.
    unsafe { (kept.make)(beside, device, description) };
    guard((), || {
        name(description, game, own);
        // SAFETY: the game's function wrote the pipeline there.
        let second = unsafe { ptr::read_volatile(&raw const second) };
        let mut pairs = PAIRS.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Some(pair), Some(ours)) = (pairs.get_mut(N), read_pointer(room))
            && ours != 0
            && second != 0
        {
            *pair = Some(Pair {
                room,
                ours,
                game: second,
            });
        }
    });
    answer
}

/// Writes the shader `with` into the description where it names `now`, and
/// answers whether it did.
fn name(description: usize, now: Shader, with: Shader) -> bool {
    let [start, end] = layout::PARTS.map(|at| {
        description
            .checked_add(at)
            .and_then(read_pointer)
            .unwrap_or(0)
    });
    // the last word is no shader's place, since its length comes behind it
    let words = (end.saturating_sub(start) / size_of::<u64>()).saturating_sub(1);
    let places = (0..words.min(LONGEST)).filter_map(|word| start.checked_add(word * 8));
    let mut found = places.filter(|&at| read_words::<2>(at) == Some(now));
    found
        .next()
        .is_some_and(|at| write_memory(at, with.map(u64::to_le_bytes).as_flattened()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: Shader = [0x7FFA_1000, 0x2600];
    const GAMES: Shader = [0x1_451B_3750, 0x1D38];

    /// Stands in for the game's function. The pipeline it makes is a number
    /// that says which shader the description names.
    unsafe extern "system-unwind" fn made(room: usize, device: usize, description: usize) -> usize {
        assert_eq!(device, 0xD0);
        let start = read_pointer(description + 8).unwrap();
        let [.., place, length] = read_words::<5>(start).unwrap();
        let pipeline = place + length;
        assert!(write_memory(room, &pipeline.to_le_bytes()));
        room
    }

    /// A row of parts with the shader behind the root signature, as the game
    /// lays it out.
    fn parts(shader: Shader) -> [u64; 5] {
        [0, 0x5160, 6, shader[0], shader[1]]
    }

    /// A description that names this many words of the row as its parts.
    fn description(row: &mut [u64; 5], words: u64) -> [u64; 3] {
        let start = row.as_mut_ptr().expose_provenance() as u64;
        [0, start, start + words * 8]
    }

    #[test]
    fn the_two_take_turns_in_the_game_s_own_room() {
        let nothing = [0; 2];
        let kept = Kept {
            make: made,
            shaders: [(nothing, nothing), (OURS, GAMES), (nothing, nothing)],
        };
        assert!(KEPT.set(kept).is_ok());
        let mut row = parts(OURS);
        let description = description(&mut row, 5);
        let mut room = [0_u64; 1];
        let at = room.as_mut_ptr().expose_provenance();
        let named = description.as_ptr().expose_provenance();
        let ours = OURS[0] + OURS[1];
        let game = GAMES[0] + GAMES[1];

        // SAFETY: the stand in takes the made up room and description, which outlive the call.
        assert_eq!(unsafe { on_make::<1>(at, 0xD0, named) }, at);
        let now = || read_words::<1>(at).unwrap();
        assert_eq!(now(), [ours]);
        assert_eq!(read_words::<5>(row.as_ptr().addr()), Some(parts(OURS)));

        rest(true);
        assert_eq!(now(), [game]);
        rest(true);
        assert_eq!(now(), [game]);
        rest(false);
        assert_eq!(now(), [ours]);

        // another renderer took the room for something else
        assert!(write_memory(at, &7_u64.to_le_bytes()));
        rest(true);
        assert_eq!(now(), [7]);

        // one whose description names another shader is made once
        // SAFETY: as above.
        unsafe { on_make::<0>(at, 0xD0, named) };
        assert!(PAIRS.lock().unwrap()[0].is_none());
    }

    #[test]
    fn a_shader_is_named_in_place_of_the_one_with_its_place_and_length() {
        let (short, moved) = ([OURS[0], 1], [1, OURS[1]]);
        let cases = [
            ("the shader", OURS, 5, true, GAMES),
            ("one of another length", short, 5, false, short),
            ("one at another place", moved, 5, false, moved),
            ("a row that ends before its length", OURS, 4, false, OURS),
        ];
        for (what, shader, words, answer, after) in cases {
            let mut row = parts(shader);
            let description = description(&mut row, words);
            let named = description.as_ptr().expose_provenance();
            assert_eq!(name(named, OURS, GAMES), answer, "{what}");
            let left = read_words::<5>(row.as_ptr().addr());
            assert_eq!(left, Some(parts(after)), "{what}");
        }
    }
}
