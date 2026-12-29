//! How the game gives back textures and buffers the card is done with, at
//! each known build's own spots. It does so as a frame starts, all that came
//! together three frames ago at once, and the driver takes its time over
//! each. Here they stand in line first, and a feature says how many go in a
//! frame.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use acevo_sys::game::{self, CallSpot, OldMemory, layout};

use crate::buffer_freeing;
use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use crate::process::read_words;

/// Empties a list of the game's.
type Empty = unsafe extern "system-unwind" fn(streaming: usize, list: usize);

/// Gives back the texture or buffer that the game's note at `note` is of.
type GiveBack = unsafe extern "system-unwind" fn(note: usize);

/// Frees the note itself, of `size` bytes.
type Free = unsafe extern "system-unwind" fn(note: usize, size: usize);

/// What a frame has given back so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Share {
    /// How many stood in line as the frame began with it.
    pub line: usize,
    pub given: usize,
    /// How many bytes of the card's those still in line hold.
    pub waiting: u64,
    /// How long the frame has spent on it.
    pub spent: Duration,
}

/// What a feature answers and hears, on the thread that draws, each at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// Whether the frame gives back one more.
    pub go_on: fn(&Share) -> bool,
    /// The frame is done with it.
    pub done: fn(&Share),
    /// So many were still in line as the game made a new renderer. What they
    /// belonged to is gone, so nobody touches them any more.
    pub left_alone: fn(usize),
}

struct Installed {
    empty: Empty,
    give_back: GiveBack,
    free: Free,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether the list being emptied goes into the line.
static KEEPS: AtomicBool = AtomicBool::new(false);

/// One texture or buffer that waits to be given back.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    note: usize,
    /// The note's own size.
    size: usize,
    /// The bytes of the card's.
    bytes: u64,
}

/// Those that wait, the oldest first.
#[derive(Debug)]
struct Line {
    /// The streaming object they belong to.
    streaming: usize,
    waiting: VecDeque<Waiting>,
    bytes: u64,
}

/// Used by the thread that draws alone, for a moment each, and never held
/// over a call into the game.
static LINE: Mutex<Line> = Mutex::new(Line {
    streaming: 0,
    waiting: VecDeque::new(),
    bytes: 0,
});

/// Why the game gives back everything at once as it always did.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how {0} gives back card memory")]
    NotOnThisBuild(&'static str),
    #[error("the game's old card memory is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then has `policy` say how much goes back
/// in a frame.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let old = build.old_memory.as_ref();
    let (old, freeing) = old
        .zip(build.buffer_freeing.as_ref())
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, old)?;
    buffer_freeing::check(image, freeing)?;
    let address = |spot: &CallSpot| image.address(spot.thunk).ok_or(PatchError::OutOfReach);
    let (empty, give_back, free) = (
        address(&old.frame)?,
        address(&old.give_back)?,
        address(&old.free)?,
    );
    let installed = Installed {
        // SAFETY: both calls checked above hand the thunk the streaming object and the list alone, and read nothing it answers.
        empty: unsafe { std::mem::transmute::<usize, Empty>(empty) },
        // SAFETY: the call checked above hands the thunk the note alone, and its answer is not read.
        give_back: unsafe { std::mem::transmute::<usize, GiveBack>(give_back) },
        // SAFETY: the call checked above hands the thunk the note and its size alone, and its answer is not read.
        free: unsafe { std::mem::transmute::<usize, Free>(free) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (frame, all): (Empty, Empty) = (on_frame, on_all);
    let (give_back, free): (GiveBack, Free) = (on_give_back, on_free);
    for (spot, ours) in [
        (&old.all, all as usize),
        (&old.give_back, give_back as usize),
        (&old.free, free as usize),
        // the one that has anything wait at all comes last
        (&old.frame, frame as usize),
    ] {
        let cave = Cave::reserve(image, code::JUMP_LEN)?;
        cave.fill(&code::jump(ours))?;
        let call = spot
            .run
            .checked_add(spot.call_at)
            .ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, spot.thunk, cave.address())?;
    }
    Ok(())
}

fn check(image: Image, old: &OldMemory) -> Result<(), PatchError> {
    image.check(&[
        (old.frame.run, old.frame.bytes),
        (old.all.run, old.all.bytes),
        (old.give_back.run, old.give_back.bytes),
        (old.free.run, old.free.bytes),
        (old.give_back.thunk, &old.give_back_thunk_bytes),
    ])
}

/// A frame starts, and the game empties the list of three frames ago.
unsafe extern "system-unwind" fn on_frame(streaming: usize, list: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    let known = guard(false, || {
        belong_to(streaming, installed.policy);
        true
    });
    KEEPS.store(known, Ordering::Release);
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.empty)(streaming, list) };
    KEEPS.store(false, Ordering::Release);
    let since = Instant::now();
    let mut share = Share {
        line: line().waiting.len(),
        ..Share::default()
    };
    while let Some(oldest) = next(&mut share, installed.policy, since) {
        // SAFETY: the note came from the game's own list, and the line gives each out once.
        unsafe { end(installed, oldest) };
        share.given = share.given.saturating_add(1);
    }
    share.spent = since.elapsed();
    if share.line > 0 {
        guard((), || (installed.policy.done)(&share));
    }
}

/// The game empties all of its lists, the card being done with everything.
unsafe extern "system-unwind" fn on_all(streaming: usize, list: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    KEEPS.store(false, Ordering::Release);
    guard((), || belong_to(streaming, installed.policy));
    while let Some(oldest) = oldest() {
        // SAFETY: as in `on_frame`.
        unsafe { end(installed, oldest) };
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.empty)(streaming, list) };
}

/// The game gives back one texture or buffer. One that goes into the line
/// does so with its note, right after.
unsafe extern "system-unwind" fn on_give_back(note: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    if !KEEPS.load(Ordering::Acquire) {
        // SAFETY: the game's own function with the argument the game passed.
        unsafe { (installed.give_back)(note) };
    }
}

/// The game frees the note of the one it just gave back.
unsafe extern "system-unwind" fn on_free(note: usize, size: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    if !KEEPS.load(Ordering::Acquire) {
        // SAFETY: the game's own function with the arguments the game passed.
        unsafe { (installed.free)(note, size) };
        return;
    }
    let waiting = Waiting {
        note,
        size,
        bytes: 0,
    };
    let kept = guard(false, || {
        let bytes = note
            .checked_add(layout::CARD_MEMORY_SIZE)
            .and_then(read_words);
        line().push(Waiting {
            bytes: bytes.map_or(0, |[bytes]| bytes),
            ..waiting
        });
        true
    });
    if !kept {
        // SAFETY: the game's list just handed this one out, and the line did not take it.
        unsafe { end(installed, waiting) };
    }
}

/// Gives back what the note is of and frees the note, as the game does.
///
/// # Safety
/// The note has to come from the game's own list, and only once.
unsafe fn end(installed: &Installed, waiting: Waiting) {
    // SAFETY: the game's own function with the argument the game would pass.
    unsafe { (installed.give_back)(waiting.note) };
    // SAFETY: as above, right after it as the game does.
    unsafe { (installed.free)(waiting.note, waiting.size) };
}

/// The oldest in line, where the frame is to give back one more. A rule that
/// fails has everything go, as the game does it.
fn next(share: &mut Share, policy: Policy, since: Instant) -> Option<Waiting> {
    share.waiting = line().bytes;
    share.spent = since.elapsed();
    if share.given >= share.line || !guard(true, || (policy.go_on)(share)) {
        return None;
    }
    oldest()
}

/// Takes the oldest out of the line, which is free again before the game is
/// called.
fn oldest() -> Option<Waiting> {
    line().pop()
}

/// The line is of `streaming` from now on.
fn belong_to(streaming: usize, policy: Policy) {
    let left = {
        let mut line = line();
        if line.streaming == streaming {
            return;
        }
        line.streaming = streaming;
        line.bytes = 0;
        std::mem::take(&mut line.waiting).len()
    };
    if left > 0 {
        (policy.left_alone)(left);
    }
}

fn line() -> MutexGuard<'static, Line> {
    LINE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Line {
    fn push(&mut self, waiting: Waiting) {
        self.waiting.push_back(waiting);
        self.bytes = self.bytes.saturating_add(waiting.bytes);
    }

    fn pop(&mut self) -> Option<Waiting> {
        let oldest = self.waiting.pop_front()?;
        self.bytes = self.bytes.saturating_sub(oldest.bytes);
        Some(oldest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the stand ins for the game's functions and the policy were told,
    /// in order.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Told {
        /// The game's function goes over a list of so many.
        Empties(usize),
        /// A texture of so many bytes.
        GivenBack(u64),
        Freed(u64, usize),
        /// How many of how many, and the bytes left in line.
        Done(usize, usize, u64),
        LeftAlone(usize),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    fn tell(told: Told) {
        TOLD.lock().unwrap().push(told);
    }

    fn told() -> Vec<Told> {
        std::mem::take(&mut *TOLD.lock().unwrap())
    }

    /// The game's note of a texture, as many words as it has.
    type Note = [u64; 7];

    fn note(bytes: u64) -> Note {
        let mut note = [0; 7];
        note[layout::CARD_MEMORY_SIZE / 8] = bytes;
        note
    }

    fn bytes_of(note: usize) -> u64 {
        let [bytes] = read_words(note + layout::CARD_MEMORY_SIZE).unwrap();
        bytes
    }

    /// Goes over a list as the game does, through the calls the mod stands
    /// at.
    unsafe extern "system-unwind" fn empty(_streaming: usize, list: usize) {
        // SAFETY: every test hands a list of its own that outlives the call.
        let list = unsafe { &*std::ptr::with_exposed_provenance::<Vec<Note>>(list) };
        tell(Told::Empties(list.len()));
        for note in list {
            let note = std::ptr::from_ref(note).addr();
            // SAFETY: the stand ins only read the note.
            unsafe { on_give_back(note) };
            // SAFETY: as above.
            unsafe { on_free(note, size_of::<Note>()) };
        }
    }

    unsafe extern "system-unwind" fn give_back(note: usize) {
        tell(Told::GivenBack(bytes_of(note)));
    }

    unsafe extern "system-unwind" fn free(note: usize, size: usize) {
        tell(Told::Freed(bytes_of(note), size));
    }

    /// The bytes in line at which the feature fails.
    const FAILS: u64 = 13;

    /// Two in a frame, and all above 100 bytes.
    const TWO: Policy = Policy {
        go_on: |share| {
            assert_ne!(share.waiting, FAILS, "the mod's own work failed");
            share.given < 2 || share.waiting > 100
        },
        done: |share| tell(Told::Done(share.given, share.line, share.waiting)),
        left_alone: |left| tell(Told::LeftAlone(left)),
    };

    fn at(list: &Vec<Note>) -> usize {
        std::ptr::from_ref(list).expose_provenance()
    }

    /// What is told as one texture goes back.
    fn gone(bytes: u64) -> [Told; 2] {
        [
            Told::GivenBack(bytes),
            Told::Freed(bytes, size_of::<Note>()),
        ]
    }

    #[test]
    fn what_the_card_is_done_with_goes_back_a_few_in_a_frame() {
        let installed = Installed {
            empty,
            give_back,
            free,
            policy: TWO,
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(install(TWO), Err(InstallError::AlreadyInstalled)));
        let lists: Vec<Vec<Note>> = [
            &[1, 2, 3, 4, 5][..],
            &[6],
            &[],
            &[200, 90, 7],
            &[13],
            &[8, 9],
        ]
        .iter()
        .map(|list| list.iter().copied().map(note).collect())
        .collect();
        let [five, one, none, large, failing, two] = &lists[..] else {
            panic!("six lists");
        };
        // SAFETY: the stand in reads the list alone, which outlives every call, here and below.
        let frame = |list: &Vec<Note>| unsafe { on_frame(1, at(list)) };

        // the oldest go first, two a frame, and the rest waits
        frame(five);
        let mut expected = vec![Told::Empties(5)];
        expected.extend([1, 2].map(gone).concat());
        expected.push(Told::Done(2, 5, 12));
        assert_eq!(told(), expected);
        frame(one);
        let mut expected = vec![Told::Empties(1)];
        expected.extend([3, 4].map(gone).concat());
        expected.push(Told::Done(2, 4, 11));
        assert_eq!(told(), expected);
        // a frame in which nothing new comes goes on with it
        frame(none);
        let mut expected = vec![Told::Empties(0)];
        expected.extend([5, 6].map(gone).concat());
        expected.push(Told::Done(2, 2, 0));
        assert_eq!(told(), expected);
        // and one with nothing in line does nothing
        frame(none);
        assert_eq!(told(), [Told::Empties(0)]);

        // the rule knows how much waits
        frame(large);
        let mut expected = vec![Told::Empties(3)];
        expected.extend([200, 90].map(gone).concat());
        expected.push(Told::Done(2, 3, 7));
        assert_eq!(told(), expected);

        // before the game goes on without its renderer all of it goes, the oldest first
        // SAFETY: as above.
        unsafe { on_all(1, at(two)) };
        let mut expected = gone(7).to_vec();
        expected.push(Told::Empties(2));
        expected.extend([8, 9].map(gone).concat());
        assert_eq!(told(), expected);

        // a rule that fails has everything go as the game does it
        frame(failing);
        let mut expected = vec![Told::Empties(1)];
        expected.extend(gone(13));
        expected.push(Told::Done(1, 1, 0));
        assert_eq!(told(), expected);

        // what is left of a renderer that is gone is never touched
        frame(five);
        told();
        // SAFETY: as above.
        unsafe { on_frame(2, at(none)) };
        assert_eq!(told(), [Told::LeftAlone(3), Told::Empties(0)]);
        frame(five);
        told();
        // SAFETY: as above.
        unsafe { on_all(3, at(one)) };
        let mut expected = vec![Told::LeftAlone(3), Told::Empties(1)];
        expected.extend(gone(6));
        assert_eq!(told(), expected);
        assert_eq!(line().bytes, 0);
    }

    #[test]
    fn a_program_whose_bytes_differ_is_left_alone() {
        // the test's own program has none of the game's code
        let old = game::V0_10_2.old_memory.as_ref().unwrap();
        assert!(matches!(
            check(Image::main().unwrap(), old),
            Err(PatchError::BytesDiffer { rva }) if rva == old.frame.run
        ));
    }
}
