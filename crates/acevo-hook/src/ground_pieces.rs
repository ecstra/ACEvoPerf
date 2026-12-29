//! How many pieces of the free roam ground the game lays out at once, at
//! each known build's own spots. Four is its own number, whatever the threads
//! it has. Here a feature may have sixteen at work for a while. The game's
//! lists of the places the pieces work in are made longer for that.

mod stub;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use acevo_sys::game::{
    self,
    ground_pieces::{GroundPieces, Number},
};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite, redirect_call};

/// The game's own number at once, and how many of them may be of the kind
/// that can wait.
const OWN: i32 = 4;
const OWN_OF_SECOND_KIND: u32 = 3;

/// The same while there is a hurry. The game marks the places that are taken
/// in one word of 32 bits, so there is room for more.
const IN_A_HURRY: u8 = 16;
const IN_A_HURRY_OF_SECOND_KIND: u32 = 15;

/// Counts the pieces at work.
type Count = unsafe extern "system-unwind" fn(list: usize) -> i32;

/// What a feature hears and answers, on the one thread that lays the ground
/// out right then, each at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// A ground was made anew.
    pub made: fn(),
    /// Pieces are missing. Whether as many as can be shall be at work.
    pub hurries: fn() -> bool,
}

struct Installed {
    count: Count,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether a ground was made since the last look, written by the cave.
static MADE: AtomicBool = AtomicBool::new(false);

/// The most pieces of the second kind, read by the cave.
static SECOND_KIND: AtomicU32 = AtomicU32::new(OWN_OF_SECOND_KIND);

/// Why the ground is laid out four pieces at a time.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how {0} lays out its ground")]
    NotOnThisBuild(&'static str),
    #[error("the laying out of the ground is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` say when there is a
/// hurry.
// #[gamma::skip(reason = "only the game's own exe has the bytes this checks and changes")]
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let pieces = build
        .ground_pieces
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, pieces)?;
    let count = image
        .address(pieces.count.function)
        .ok_or(PatchError::OutOfReach)?;
    let installed = Installed {
        // SAFETY: the start of the game's function, whose bytes checked above read the list alone and answer how long it is.
        count: unsafe { std::mem::transmute::<usize, Count>(count) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let cave = filled_cave(image, pieces)?;
    // the lists are longer before anything goes past the fourth place, so whatever fails on the way leaves the game its own four
    longer(image, &pieces.other_lists)?;
    leave_for(image, &pieces.made, cave.address(), stub::MADE_AT)?;
    for walk in &pieces.walks {
        longer(image, walk)?;
    }
    leave_for(
        image,
        &pieces.second_kind,
        cave.address(),
        stub::SECOND_KIND_AT,
    )?;
    for asked in &pieces.asked {
        let call = asked
            .run
            .checked_add(asked.call_at)
            .ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, asked.thunk, cave.address())?;
    }
    Ok(())
}

fn check(image: Image, pieces: &GroundPieces) -> Result<(), PatchError> {
    let behind = |number: &Number| number.at.checked_add(number.bytes.len());
    let lists = behind(&pieces.made).ok_or(PatchError::OutOfReach)?;
    let [first, second, third] = &pieces.walks;
    let [any, each] = &pieces.asked;
    image.check(&[
        (pieces.made.at, pieces.made.bytes),
        (lists, &pieces.lists_bytes),
        (pieces.other_lists.at, pieces.other_lists.bytes),
        (first.at, first.bytes),
        (second.at, second.bytes),
        (third.at, third.bytes),
        (any.run, any.bytes),
        (each.run, each.bytes),
        (pieces.count.at, &pieces.count.jump),
        (pieces.count.function, pieces.count.bytes),
        (pieces.second_kind.at, pieces.second_kind.bytes),
    ])
}

/// The cave for the three spots that need more than another number.
// #[gamma::skip(reason = "only the game's own exe has the places this goes back to")]
fn filled_cave(image: Image, pieces: &GroundPieces) -> Result<Cave, PatchError> {
    let address = |rva: Option<usize>| {
        rva.and_then(|rva| image.address(rva))
            .ok_or(PatchError::OutOfReach)
    };
    let (made, second) = (&pieces.made, &pieces.second_kind);
    let one_more = second.at.checked_add(second.bytes.len());
    let ours: Count = on_count;
    let places = stub::Places {
        count: ours as usize,
        made: (&raw const MADE).expose_provenance(),
        after_made: address(made.at.checked_add(made.bytes.len()))?,
        most: (&raw const SECOND_KIND).expose_provenance(),
        one_more: address(one_more)?,
        enough: address(one_more.and_then(|next| jump_target(next, second.bytes)))?,
    };
    let cave = Cave::reserve(image, stub::LEN)?;
    let code = stub::cave(cave.address(), IN_A_HURRY, &places).ok_or(PatchError::OutOfReach)?;
    cave.fill(&code)?;
    Ok(cave)
}

/// Where the jump at the end of `bytes` goes, which end at `next`.
fn jump_target(next: usize, bytes: &[u8]) -> Option<usize> {
    let offset = i32::from_le_bytes(*bytes.last_chunk()?);
    next.checked_add_signed(isize::try_from(offset).ok()?)
}

/// Makes a length or a walk as long as a hurry needs it.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
fn longer(image: Image, number: &Number) -> Result<(), PatchError> {
    let with = with_number(number).ok_or(PatchError::OutOfReach)?;
    overwrite(image, number.at, number.bytes, &with)
}

/// The instruction's bytes with the other number.
fn with_number(number: &Number) -> Option<Vec<u8>> {
    let mut with = number.bytes.to_vec();
    *with.get_mut(number.number)? = IN_A_HURRY;
    Some(with)
}

/// Puts a jump to the part of the cave at `part` in place of the instruction.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
fn leave_for(image: Image, number: &Number, cave: usize, part: usize) -> Result<(), PatchError> {
    let from = image.address(number.at).ok_or(PatchError::OutOfReach)?;
    let to = cave.checked_add(part).ok_or(PatchError::OutOfReach)?;
    let with = jump_from(from, to, number.bytes.len()).ok_or(PatchError::OutOfReach)?;
    overwrite(image, number.at, number.bytes, &with)
}

/// The jump from one address to another, filled up to `len` bytes with
/// instructions that do nothing.
fn jump_from(from: usize, to: usize, len: usize) -> Option<Vec<u8>> {
    // a jump differs from a call in its first byte alone
    let [_, d0, d1, d2, d3] = code::call(from, to)?;
    let mut jump = vec![0xE9, d0, d1, d2, d3];
    if jump.len() > len {
        return None;
    }
    jump.resize(len, code::NOP);
    Some(jump)
}

/// The game asks how many pieces are at work, to hold that against four.
unsafe extern "system-unwind" fn on_count(list: usize) -> i32 {
    let Some(installed) = INSTALLED.get() else {
        // as many as the game has at once, so it hands out none
        return OWN;
    };
    // SAFETY: the game's own function with the list the game passed.
    let count = unsafe { (installed.count)(list) };
    guard(count, || answer(installed.policy, count))
}

/// What the game hears in place of `count`.
fn answer(policy: Policy, count: i32) -> i32 {
    if MADE.swap(false, Ordering::Relaxed) {
        (policy.made)();
    }
    let hurries = (policy.hurries)();
    let (most, of_second_kind) = if hurries {
        (i32::from(IN_A_HURRY), IN_A_HURRY_OF_SECOND_KIND)
    } else {
        (OWN, OWN_OF_SECOND_KIND)
    };
    SECOND_KIND.store(of_second_kind, Ordering::Relaxed);
    // it hands out another where it hears less than its own number
    if count < most {
        count.min(OWN - 1)
    } else {
        OWN
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    static HEARD: Mutex<Vec<&str>> = Mutex::new(Vec::new());

    /// One test at a time uses the marks the cave shares with the mod.
    static ALONE: Mutex<()> = Mutex::new(());

    const HURRY: Policy = Policy {
        made: || HEARD.lock().unwrap().push("made"),
        hurries: || {
            HEARD.lock().unwrap().push("asked");
            true
        },
    };

    const NO_HURRY: Policy = Policy {
        made: || {},
        hurries: || false,
    };

    #[test]
    fn the_game_hands_out_pieces_up_to_its_own_four_and_up_to_sixteen_in_a_hurry() {
        let _alone = ALONE.lock();
        for (policy, most, of_second_kind) in [(NO_HURRY, 4, 3), (HURRY, 16, 15), (NO_HURRY, 4, 3)]
        {
            for count in 0..20 {
                let heard = answer(policy, count);
                assert_eq!(heard < 4, count < most, "{count} of {most}");
                assert!(heard >= 0 && heard <= count.max(4));
            }
            assert_eq!(SECOND_KIND.load(Ordering::Relaxed), of_second_kind);
        }
    }

    #[test]
    fn a_new_ground_is_told_once_and_before_the_asking() {
        let _alone = ALONE.lock();
        MADE.store(true, Ordering::Relaxed);
        HEARD.lock().unwrap().clear();
        answer(HURRY, 0);
        answer(HURRY, 1);
        assert_eq!(*HEARD.lock().unwrap(), ["made", "asked", "asked"]);
        SECOND_KIND.store(OWN_OF_SECOND_KIND, Ordering::Relaxed);
    }

    #[test]
    fn every_length_and_walk_changes_in_its_number_alone() {
        let pieces = game::V0_10_2.ground_pieces.as_ref().unwrap();
        for number in [&pieces.other_lists].into_iter().chain(&pieces.walks) {
            let with = with_number(number).unwrap();
            assert_eq!(with.len(), number.bytes.len());
            for (at, (new, old)) in with.iter().zip(number.bytes).enumerate() {
                let wanted = if at == number.number { 16 } else { *old };
                assert_eq!(*new, wanted, "{:X} at {at}", number.at);
            }
        }
        let none = Number {
            at: 0,
            bytes: &[1, 2],
            number: 2,
        };
        assert_eq!(with_number(&none), None);
    }

    #[test]
    fn a_jump_takes_the_whole_place_of_what_it_is_put_for() {
        assert_eq!(
            jump_from(0x1000, 0x1105, 7),
            Some(vec![0xE9, 0, 1, 0, 0, 0x90, 0x90])
        );
        assert_eq!(jump_from(0x1000, 0x1105, 5).unwrap().len(), 5);
        assert_eq!(jump_from(0x1000, 0x1105, 4), None);
        assert_eq!(jump_from(0x1000, 0x1_0000_0000, 7), None);
    }

    #[test]
    fn the_way_out_is_read_from_the_game_s_own_jump() {
        let second = &game::V0_10_2.ground_pieces.as_ref().unwrap().second_kind;
        let next = second.at + second.bytes.len();
        assert_eq!(jump_target(next, second.bytes), Some(0xCA_1310));
        assert_eq!(jump_target(5, &[0xE9, 0xFB, 0xFF, 0xFF, 0xFF]), Some(0));
        assert_eq!(jump_target(5, &[1, 2, 3]), None);
    }

    #[test]
    fn an_exe_nobody_knows_keeps_its_own_four() {
        assert!(matches!(
            install(NO_HURRY),
            Err(InstallError::OtherBuild(_) | InstallError::NoStamp)
        ));
    }

    #[test]
    fn a_program_whose_bytes_differ_is_left_alone() {
        // the test's own program has none of the game's code
        let pieces = game::V0_10_2.ground_pieces.as_ref().unwrap();
        assert!(matches!(
            check(Image::main().unwrap(), pieces),
            Err(PatchError::BytesDiffer { rva }) if rva == pieces.made.at
        ));
    }

    #[test]
    fn before_the_install_the_game_hands_out_none() {
        // SAFETY: without an install the list is not looked at.
        assert_eq!(unsafe { on_count(0) }, 4);
    }
}
