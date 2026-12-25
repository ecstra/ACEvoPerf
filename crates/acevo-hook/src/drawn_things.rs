//! Where the things of a frame are drawn, on their way to the card, at each
//! known build's own spots. A development build listens to find what makes
//! them flash in other places (BUG-028). Nothing here changes what the game
//! does.
//!
//! Cars, people and what else is drawn one by one stand in lists made anew
//! for each frame, and their places reach the card in one of two upload
//! buffers that take turns. Houses, roads and plants are instances, written
//! to the card once and again where they change.

mod read;

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use acevo_sys::game::{self, CallSpot, DrawnThings, layout};

use crate::frame_end::{self, FrameEnd};
use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite, redirect_call};
use crate::process::read_pointer;

pub use read::{Thing, size};

/// Takes room for a finished list's things.
type List = unsafe extern "system-unwind" fn(renderer: usize, list: usize);

/// Empties the upload buffer of the frame before the last and moves on to
/// it.
type Empty = unsafe extern "system-unwind" fn(streaming: usize);

/// Writes to a place on the card, whose number of bytes from the store's
/// start lies at `place`, from `before` bytes behind it on.
type Write = unsafe extern "system-unwind" fn(
    store: usize,
    place: usize,
    from: usize,
    bytes: usize,
    before: usize,
);

/// How much of a frame's upload buffer was taken, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Upload {
    /// As the frame's lists were on their way to the card.
    pub at_the_end: u64,
    /// As the next frame starts.
    pub at_the_next: u64,
}

/// One write of instances.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instances {
    /// Where the first one lies in the card's store, in bytes.
    pub at: u64,
    pub count: usize,
    /// Where the first one stands in the world, in metres.
    pub first: [f32; 3],
}

/// Who hears of it, on the game's own threads, so each answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    /// The things of a finished list, or nothing where it did not read as
    /// one.
    pub list: fn(Option<Vec<Thing>>),
    /// A frame starts. The upload is the last frame's, nothing where it did
    /// not read.
    pub frame: fn(Option<Upload>),
    pub instances: fn(Instances),
}

struct Installed {
    list: List,
    empty: Empty,
    write: Write,
    listener: Listener,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// What was taken at the end of the frame before, `NONE` where that did not
/// read.
static ENDED: AtomicU64 = AtomicU64::new(NONE);
const NONE: u64 = u64::MAX;

/// Why nothing is heard of what is drawn.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} keeps what it draws")]
    NotOnThisBuild(&'static str),
    #[error("what is drawn is already listened to")]
    AlreadyInstalled,
    #[error(transparent)]
    FrameEnd(#[from] frame_end::InstallError),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then tells `listener` of each list, each
/// frame and each write of instances.
pub fn install(listener: Listener) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let drawn = build
        .drawn_things
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, drawn)?;
    let [first, second] = &drawn.instances;
    let address = |rva: usize| image.address(rva).ok_or(PatchError::OutOfReach);
    let (list, empty, write) = (
        address(drawn.list)?,
        address(drawn.empty.thunk)?,
        address(first.thunk)?,
    );
    let installed = Installed {
        // SAFETY: the start of the game's function, whose bytes checked above take the list out of `rdx`.
        list: unsafe { std::mem::transmute::<usize, List>(list) },
        // SAFETY: the thunk to the game's emptying, whose call checked above hands it the streaming object alone.
        empty: unsafe { std::mem::transmute::<usize, Empty>(empty) },
        // SAFETY: the thunk to the game's write, whose two calls checked above hand it these five arguments.
        write: unsafe { std::mem::transmute::<usize, Write>(write) },
        listener,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    frame_end::listen(on_frame_end)?;
    let ours: Empty = on_empty;
    redirect(image, &drawn.empty, ours as usize)?;
    let ours: Write = on_write;
    for spot in [first, second] {
        redirect(image, spot, ours as usize)?;
    }
    let ours: List = on_list;
    let cave = jump_to(image, ours as usize)?;
    // the thunk's jump differs from a call in its first byte alone
    let [_, d0, d1, d2, d3] =
        code::call(address(drawn.list_thunk)?, cave.address()).ok_or(PatchError::OutOfReach)?;
    let [jump, ..] = drawn.list_thunk_bytes;
    overwrite(
        image,
        drawn.list_thunk,
        &drawn.list_thunk_bytes,
        &[jump, d0, d1, d2, d3],
    )?;
    Ok(())
}

fn check(image: Image, drawn: &DrawnThings) -> Result<(), PatchError> {
    let [first, second] = &drawn.instances;
    image.check(&[
        (drawn.list_thunk, &drawn.list_thunk_bytes),
        (drawn.list, &drawn.list_bytes),
        (drawn.step, &drawn.step_bytes),
        (drawn.mesh, &drawn.mesh_bytes),
        (drawn.detail, &drawn.detail_bytes),
        (drawn.place, &drawn.place_bytes),
        (drawn.places, &drawn.places_bytes),
        (drawn.last, &drawn.last_bytes),
        (drawn.empty.run, drawn.empty.bytes),
        (drawn.count, &drawn.count_bytes),
        (drawn.buffer, &drawn.buffer_bytes),
        (drawn.taken, &drawn.taken_bytes),
        (first.run, first.bytes),
        (second.run, second.bytes),
    ])
}

/// A jump to `target` near the exe.
fn jump_to(image: Image, target: usize) -> Result<Cave, PatchError> {
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    cave.fill(&code::jump(target))?;
    Ok(cave)
}

fn redirect(image: Image, spot: &CallSpot, target: usize) -> Result<(), PatchError> {
    let cave = jump_to(image, target)?;
    let call = spot
        .run
        .checked_add(spot.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, spot.thunk, cave.address())
}

/// A list is finished. The game takes its room first.
unsafe extern "system-unwind" fn on_list(renderer: usize, list: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.list)(renderer, list) };
    guard((), || (installed.listener.list)(read::things(list)));
}

fn on_frame_end(end: &FrameEnd) {
    let taken = end.streaming().and_then(read::taken);
    ENDED.store(taken.unwrap_or(NONE), Ordering::Relaxed);
}

/// A frame starts, and the count still stands on the last one.
unsafe extern "system-unwind" fn on_empty(streaming: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    guard((), || {
        let ended = Some(ENDED.swap(NONE, Ordering::Relaxed)).filter(|&ended| ended != NONE);
        let upload = ended.zip(read::taken(streaming));
        (installed.listener.frame)(upload.map(|(at_the_end, at_the_next)| Upload {
            at_the_end,
            at_the_next,
        }));
    });
    // SAFETY: the game's own function with the argument the game passed.
    unsafe { (installed.empty)(streaming) };
}

unsafe extern "system-unwind" fn on_write(
    store: usize,
    place: usize,
    from: usize,
    bytes: usize,
    before: usize,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    guard((), || {
        if let Some(instances) = written(place, from, bytes, before) {
            (installed.listener.instances)(instances);
        }
    });
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.write)(store, place, from, bytes, before) };
}

/// The instances of a write, or nothing where it has none or their place on
/// the card is not given yet, as the game itself looks at it.
fn written(place: usize, from: usize, bytes: usize, before: usize) -> Option<Instances> {
    let count = bytes / layout::INSTANCE_BYTES;
    let start = read_pointer(place).filter(|&start| start != usize::MAX && count > 0)?;
    Some(Instances {
        at: u64::try_from(start.checked_add(before)?).ok()?,
        count,
        first: read::first_instance(from)?,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// What the stand ins for the game's functions and the listener were
    /// told, in order.
    #[derive(Debug, PartialEq)]
    enum Told {
        List(usize, usize),
        Things(Option<usize>),
        Empty(usize),
        Frame(Option<Upload>),
        Write([usize; 5]),
        Instances(Instances),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    fn tell(told: Told) {
        TOLD.lock().unwrap().push(told);
    }

    fn told() -> Vec<Told> {
        std::mem::take(&mut *TOLD.lock().unwrap())
    }

    unsafe extern "system-unwind" fn list(renderer: usize, list: usize) {
        tell(Told::List(renderer, list));
    }

    unsafe extern "system-unwind" fn empty(streaming: usize) {
        tell(Told::Empty(streaming));
    }

    unsafe extern "system-unwind" fn write(
        store: usize,
        place: usize,
        from: usize,
        bytes: usize,
        before: usize,
    ) {
        tell(Told::Write([store, place, from, bytes, before]));
    }

    #[test]
    fn the_game_s_calls_go_on_and_the_listener_hears_of_each() {
        let listener = Listener {
            list: |things| tell(Told::Things(things.map(|things| things.len()))),
            frame: |upload| tell(Told::Frame(upload)),
            instances: |instances| tell(Told::Instances(instances)),
        };
        let installed = Installed {
            list,
            empty,
            write,
            listener,
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(
            install(listener),
            Err(InstallError::AlreadyInstalled)
        ));

        // two vectors with nothing in them make an empty list
        let nothing = [0_usize; 8];
        let at = nothing.as_ptr().addr();
        // SAFETY: the stand in and the reading only look at the list above.
        unsafe { on_list(1, at) };
        assert_eq!(told(), [Told::List(1, at), Told::Things(Some(0))]);
        // SAFETY: as above, and no list lies at 8.
        unsafe { on_list(1, 8) };
        assert_eq!(told(), [Told::List(1, 8), Told::Things(None)]);

        // one buffer for both turns, in which 300 bytes are taken
        let mut buffer = [0_u64; layout::UPLOAD_TAKEN / 8 + 1];
        buffer[layout::UPLOAD_TAKEN / 8] = 300;
        let count = 7_u32;
        let mut streaming = [0_usize; layout::UPLOAD_COUNT / 8 + 1];
        let first = layout::UPLOAD_BUFFERS / 8;
        streaming[first..first + 2].fill(buffer.as_ptr().addr());
        streaming[layout::UPLOAD_COUNT / 8] = (&raw const count).addr();
        let streaming = streaming.as_ptr().addr();
        ENDED.store(260, Ordering::SeqCst);
        // SAFETY: the stand in takes any address, and the reading looks at the objects above.
        unsafe { on_empty(streaming) };
        let upload = Upload {
            at_the_end: 260,
            at_the_next: 300,
        };
        assert_eq!(told(), [Told::Frame(Some(upload)), Told::Empty(streaming)]);
        // a start with no end before it
        // SAFETY: as above.
        unsafe { on_empty(streaming) };
        assert_eq!(told(), [Told::Frame(None), Told::Empty(streaming)]);

        let start = 0x4000_usize;
        let place = (&raw const start).addr();
        let from = [1.0_f32, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let from = from.as_ptr().addr();
        // SAFETY: the stand in takes any arguments, and the reading looks at the values above.
        unsafe { on_write(5, place, from, 32, 0x20) };
        let instances = Instances {
            at: 0x4020,
            count: 1,
            first: [1.0, 2.0, 3.0],
        };
        assert_eq!(
            told(),
            [
                Told::Instances(instances),
                Told::Write([5, place, from, 32, 0x20])
            ]
        );
        // no instance, and a place on the card not given yet
        let none = usize::MAX;
        for (place, bytes) in [(place, 0), ((&raw const none).addr(), 32)] {
            // SAFETY: as above.
            unsafe { on_write(5, place, from, bytes, 0) };
            assert_eq!(told(), [Told::Write([5, place, from, bytes, 0])]);
        }
    }
}
