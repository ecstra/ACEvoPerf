//! What the game asks of the queue it draws with, and the showing of its
//! picture, at each known build's own spot. It goes into the line and the
//! game goes on at once. From the end of the first frame on the line follows
//! the queue of that frame, and until then all goes the game's own way.
//!
//! What has no place in the line waits for it first. Memory mapped into a
//! texture and the handing over of a picture to a headset wait for all of it,
//! DLSS for the pictures alone, since Streamline does not let one picture be
//! shown while it works on another.

#![expect(
    unsafe_code,
    reason = "the hook this fix has in the game, and the functions of the game behind it"
)]

use std::ffi::c_void;
use std::io;
use std::ptr::{self, NonNull};
use std::slice;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use engine::com::vtbl;
use engine::guard::guard;
use engine::orders::{self, Call, Line, Shown};
use engine::patch::code::jump;
use engine::patch::{Cave, Image, PatchError};
use engine::sys::d3d12::ID3d12CommandQueueVtbl;
use engine::sys::dxgi::IDxgiSwapChain3Vtbl;
use game::frame_end::places::CHAIN_HOLDER;
use game::frame_end::{self, FrameEnd};
use game::layout::QUEUE_HOLDER;
use game::{Unknown, running};

use super::places::{LISTS_ARGUMENTS, MARKS_IN_LINE, Places};
use super::round::{News, Next, Round};

type HResult = i32;

type Lists = unsafe extern "system" fn(
    queue: *mut c_void,
    count: u32,
    lists: *const Option<NonNull<c_void>>,
);
type Fenced =
    unsafe extern "system" fn(queue: *mut c_void, fence: *const *mut c_void, value: u64) -> HResult;
type Picture = unsafe extern "system" fn(chain: *mut c_void, interval: u32, flags: u32) -> HResult;

/// The game's own functions behind the thunks. Any of them may throw, and an
/// exception of the game's passes through the mod's frame to its handler.
type Number = unsafe extern "system-unwind" fn(holder: usize) -> u32;
type Mark = unsafe extern "system-unwind" fn(kind: u32, frame: usize) -> i32;
type Evaluate = unsafe extern "system-unwind" fn(u32, usize, usize, u32, usize) -> i32;
type Map = unsafe extern "system-unwind" fn(*const [usize; 2], usize, usize, usize, usize);
type Headset = unsafe extern "system-unwind" fn(usize, usize) -> i32;

#[derive(Clone, Copy)]
struct Theirs {
    number: Number,
    mark: Mark,
    evaluate: Evaluate,
    map: Map,
    release: Headset,
    headset: Headset,
}

/// Set before any call reaches the mod.
static THEIRS: OnceLock<Theirs> = OnceLock::new();

/// The address of the swap chain whose pictures the line takes, which is
/// told anew at the end of each frame, and how it goes round. Nobody holds
/// the latter while calling anything.
static CHAIN: AtomicUsize = AtomicUsize::new(0);
static ROUND: Mutex<Round> = Mutex::new(Round::new());

/// Hears of what the pictures tell, on the line's own thread.
static NEWS: OnceLock<fn(News)> = OnceLock::new();

/// Whether the game asks for everything itself, which a test holds against
/// the line.
static RESTS: AtomicBool = AtomicBool::new(false);

/// Whether the card makes frames of its own between the game's. Whoever shows
/// a picture then waits for it, since what the next frame asks of DLSS first
/// may not come while one is shown.
static MAKES_FRAMES: AtomicBool = AtomicBool::new(false);

static PICTURES: AtomicU64 = AtomicU64::new(0);
static WAITED: AtomicU64 = AtomicU64::new(0);

/// What it did in this session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Totals {
    /// The pictures the line showed, and after how many of them the next
    /// frame waited.
    pub pictures: u64,
    pub waited: u64,
}

/// Why the game's own thread hands its frames over.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} hands a frame over")]
    NotOnThisBuild(&'static str),
    #[error("the thread for it did not start, {0}")]
    NoThread(#[from] io::Error),
    #[error(transparent)]
    FrameEnd(#[from] frame_end::InstallError),
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, starts the thread and stands in every
/// way. Nothing goes into the line before the last of it, the end of a frame,
/// which tells the queue. `news` hears of what the pictures tell.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub fn install(news: fn(News)) -> Result<(), InstallError> {
    let (image, version) = running()?;
    let places = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    for spot in places.spots() {
        image.check(&[spot.place()])?;
    }
    for thunk in places.thunks() {
        image.check(&thunk.places())?;
    }
    let theirs = theirs(image, places)?;
    THEIRS.get_or_init(|| theirs);
    NEWS.get_or_init(|| news);
    orders::start(on_shown)?;

    let lists: Lists = on_lists;
    let lists = Cave::with(
        image,
        &[&LISTS_ARGUMENTS[..], &jump(lists as usize)].concat(),
    )?;
    places.lists.call_instead(image, lists.address())?;
    let (signal, wait): (Fenced, Fenced) = (on_signal, on_wait);
    let picture: Picture = on_picture;
    for (spot, ours) in [
        (&places.signal, signal as usize),
        (&places.wait, wait as usize),
        (&places.picture, picture as usize),
    ] {
        spot.call_instead(image, Cave::to(image, ours)?.address())?;
    }
    for (thunk, ours) in [
        (&places.number, OURS.number as usize),
        (&places.mark, OURS.mark as usize),
        (&places.evaluate, OURS.evaluate as usize),
        (&places.map, OURS.map as usize),
        (&places.release, OURS.release as usize),
        (&places.headset, OURS.headset as usize),
    ] {
        thunk.go_to_ours(image, ours)?;
    }
    frame_end::listen(on_frame_end)?;
    Ok(())
}

const OURS: Theirs = Theirs {
    number: on_number,
    mark: on_mark,
    evaluate: on_evaluate,
    map: on_map,
    release: on_release,
    headset: on_headset,
};

/// The game's six, whose bytes were checked.
// #[gamma::skip(reason = "only the game's own exe has these functions")]
fn theirs(image: Image, places: &Places) -> Result<Theirs, PatchError> {
    let [number, mark, evaluate, map, release, headset] =
        places.thunks().map(|thunk| image.at(thunk.function));
    let (release, headset) = (release?, headset?);
    Ok(Theirs {
        // SAFETY: the function whose bytes checked takes the chain's holder and answers a number.
        number: unsafe { std::mem::transmute::<usize, Number>(number?) },
        // SAFETY: as above, with the mark's kind and the frame, for Streamline's own answer.
        mark: unsafe { std::mem::transmute::<usize, Mark>(mark?) },
        // SAFETY: as above, it jumps on to Streamline's slEvaluateFeature, whose five arguments these are.
        evaluate: unsafe { std::mem::transmute::<usize, Evaluate>(evaluate?) },
        // SAFETY: as above, with the queue's holder and four more, and no answer.
        map: unsafe { std::mem::transmute::<usize, Map>(map?) },
        // SAFETY: as above, it hands two arguments on to the headset's runtime for its answer.
        release: unsafe { std::mem::transmute::<usize, Headset>(release) },
        // SAFETY: as above.
        headset: unsafe { std::mem::transmute::<usize, Headset>(headset) },
    })
}

/// Has the game ask for everything itself from the end of the frame on, for
/// as long as `rests` is so.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

pub fn totals() -> Totals {
    Totals {
        pictures: PICTURES.load(Ordering::Relaxed),
        waited: WAITED.load(Ordering::Relaxed),
    }
}

fn round() -> MutexGuard<'static, Round> {
    ROUND.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The line while it takes what the game asks for.
fn followed() -> Option<&'static Line> {
    orders::line().filter(|line| line.follows())
}

/// The frame's lists are with the card or on their way, and its picture is
/// shown next.
fn on_frame_end(end: &FrameEnd) {
    MAKES_FRAMES.store(end.makes_frames(), Ordering::Relaxed);
    let Some(line) = orders::line() else {
        return;
    };
    match (end.queue(), end.chain()) {
        (Some(queue), Some(chain)) if !RESTS.load(Ordering::Relaxed) => follow(line, queue, chain),
        _ => line.follow(ptr::null_mut()),
    }
}

/// Has the line take what is asked of the queue and the pictures of this
/// chain alone, since a picture may not pass the lists it is drawn with.
fn follow(line: &Line, queue: *mut c_void, chain: *mut c_void) {
    line.follow(queue);
    if CHAIN.swap(chain.addr(), Ordering::Relaxed) != chain.addr() {
        line.settle();
        *round() = Round::new();
    }
}

/// The line, where it takes the pictures of this chain.
fn followed_with(chain: usize) -> Option<&'static Line> {
    followed().filter(|_| CHAIN.load(Ordering::Relaxed) == chain)
}

/// The chain a holder of the game's stands for, as the game takes it.
///
/// # Safety
/// It is one of the game's holders, which lives as long as the renderer.
unsafe fn chain_of(holder: usize) -> usize {
    let [first, second] = CHAIN_HOLDER.map(|at| {
        let pointer = ptr::with_exposed_provenance::<usize>(holder.wrapping_add(at));
        // SAFETY: the caller vouches for the holder, which has a pointer at both places.
        unsafe { pointer.read() }
    });
    if second == 0 { first } else { second }
}

/// A picture was shown, on the line's own thread.
fn on_shown(shown: &Shown) {
    let news = round().shown(shown);
    if let Some(hears) = NEWS.get() {
        hears(news);
    }
}

unsafe extern "system" fn on_lists(
    queue: *mut c_void,
    count: u32,
    lists: *const Option<NonNull<c_void>>,
) {
    let lined_up = guard(false, || {
        let line = orders::line().filter(|line| line.takes(queue));
        let (Some(line), Some(queue)) = (line, NonNull::new(queue)) else {
            return false;
        };
        let Some(count) = usize::try_from(count).ok().filter(|&count| count > 0) else {
            return false;
        };
        // SAFETY: the game hands over an array of this many lists, as the call it makes takes it.
        let lists = unsafe { slice::from_raw_parts(lists, count) };
        let Some(lists) = lists.iter().copied().collect::<Option<Vec<_>>>() else {
            return false;
        };
        line.lists(queue, &lists);
        true
    });
    if !lined_up {
        orders::settle(queue);
        // SAFETY: the queue is a live ID3D12CommandQueue, whose functions the game calls the same way.
        let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
        // SAFETY: the game's own call with the arguments the game passed.
        unsafe { (table.execute_command_lists)(queue, count, lists.cast()) };
    }
}

unsafe extern "system" fn on_signal(
    queue: *mut c_void,
    fence: *const *mut c_void,
    value: u64,
) -> HResult {
    // SAFETY: the fence's holder, which the game's own code reads the same way.
    let fence = unsafe { fence.read() };
    if line_up(queue, fence, |line, queue, fence| {
        line.signal(queue, fence, value);
    }) {
        return 0;
    }
    orders::settle(queue);
    // SAFETY: the queue is a live ID3D12CommandQueue, whose functions the game calls the same way.
    let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
    // SAFETY: the game's own call with the arguments the game passed.
    unsafe { (table.signal)(queue, fence, value) }
}

unsafe extern "system" fn on_wait(
    queue: *mut c_void,
    fence: *const *mut c_void,
    value: u64,
) -> HResult {
    // SAFETY: the fence's holder, which the game's own code reads the same way.
    let fence = unsafe { fence.read() };
    if line_up(queue, fence, |line, queue, fence| {
        line.wait(queue, fence, value);
    }) {
        return 0;
    }
    orders::settle(queue);
    // SAFETY: the queue is a live ID3D12CommandQueue, whose functions the game calls the same way.
    let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
    // SAFETY: the game's own call with the arguments the game passed.
    unsafe { (table.wait)(queue, fence, value) }
}

/// Puts what is asked of the queue with a fence into the line, where the line
/// takes it.
fn line_up(
    queue: *mut c_void,
    fence: *mut c_void,
    add: impl FnOnce(&Line, NonNull<c_void>, NonNull<c_void>),
) -> bool {
    guard(false, || {
        let line = orders::line().filter(|line| line.takes(queue));
        let (Some(line), Some(queue), Some(fence)) =
            (line, NonNull::new(queue), NonNull::new(fence))
        else {
            return false;
        };
        add(line, queue, fence);
        true
    })
}

unsafe extern "system" fn on_picture(chain: *mut c_void, interval: u32, flags: u32) -> HResult {
    let answer = guard(None, || {
        let (line, chain) = (followed_with(chain.addr())?, NonNull::new(chain)?);
        // one that still waits goes first, so the game is never two ahead
        line.settle_pictures();
        round().handed();
        PICTURES.fetch_add(1, Ordering::Relaxed);
        let answer = line.picture(chain, interval, flags);
        if MAKES_FRAMES.load(Ordering::Relaxed) {
            line.settle_pictures();
        }
        Some(answer)
    });
    answer.unwrap_or_else(|| {
        // SAFETY: the chain is a live IDXGISwapChain3, whose functions the game calls the same way.
        let table = unsafe { vtbl::<IDxgiSwapChain3Vtbl>(chain) };
        // SAFETY: the game's own call with the arguments the game passed.
        unsafe { (table.present)(chain, interval, flags) }
    })
}

/// The game wants the number of the picture it draws into.
unsafe extern "system-unwind" fn on_number(holder: usize) -> u32 {
    // SAFETY: the game's own function reads the same holder the same way.
    let chain = unsafe { chain_of(holder) };
    let ahead = guard(None, || {
        let line = followed_with(chain)?;
        let next = round().next();
        match next {
            Next::Is(number) => return Some(number),
            Next::Ask => {}
            Next::Wait => {
                WAITED.fetch_add(1, Ordering::Relaxed);
                line.settle_pictures();
            }
        }
        None
    });
    ahead.unwrap_or_else(|| {
        let number = THEIRS.get().map_or(0, |theirs| {
            // SAFETY: the game's own function with the argument the game passed.
            unsafe { (theirs.number)(holder) }
        });
        guard((), || round().asked(number));
        number
    })
}

unsafe extern "system-unwind" fn on_mark(kind: u32, frame: usize) -> i32 {
    let lined_up = guard(false, || {
        let line = followed().filter(|_| MARKS_IN_LINE.contains(&kind));
        let Some(line) = line else {
            return false;
        };
        line.call(Call {
            run: |kind, frame| {
                mark(kind, frame);
            },
            kind,
            with: frame,
        });
        true
    });
    if lined_up { 0 } else { mark(kind, frame) }
}

/// Sets a mark the game's own way.
fn mark(kind: u32, frame: usize) -> i32 {
    THEIRS.get().map_or(0, |theirs| {
        // SAFETY: the game's own function with the arguments the game passed, which Streamline takes on any thread. It keeps a frame for longer than the line is.
        unsafe { (theirs.mark)(kind, frame) }
    })
}

unsafe extern "system-unwind" fn on_evaluate(
    feature: u32,
    frame: usize,
    inputs: usize,
    count: u32,
    list: usize,
) -> i32 {
    guard((), || {
        if let Some(line) = followed() {
            line.settle_pictures();
        }
    });
    THEIRS.get().map_or(0, |theirs| {
        // SAFETY: the game's own function with the arguments the game passed.
        unsafe { (theirs.evaluate)(feature, frame, inputs, count, list) }
    })
}

unsafe extern "system-unwind" fn on_map(
    holder: *const [usize; 2],
    texture: usize,
    blocks: usize,
    memory: usize,
    places: usize,
) {
    const _: () = assert!(QUEUE_HOLDER[0] == 0 && QUEUE_HOLDER[1] == size_of::<usize>());
    // SAFETY: the queue's holder, which the game's own function reads the same way.
    let [first, second] = unsafe { holder.read() };
    let queue = if second == 0 { first } else { second };
    guard((), || {
        orders::settle(ptr::with_exposed_provenance_mut(queue));
    });
    if let Some(theirs) = THEIRS.get() {
        // SAFETY: the game's own function with the arguments the game passed.
        unsafe { (theirs.map)(holder, texture, blocks, memory, places) };
    }
}

unsafe extern "system-unwind" fn on_release(chain: usize, how: usize) -> i32 {
    settle_all();
    THEIRS.get().map_or(0, |theirs| {
        // SAFETY: the game's own function with the arguments the game passed.
        unsafe { (theirs.release)(chain, how) }
    })
}

unsafe extern "system-unwind" fn on_headset(session: usize, end: usize) -> i32 {
    settle_all();
    THEIRS.get().map_or(0, |theirs| {
        // SAFETY: the game's own function with the arguments the game passed.
        unsafe { (theirs.headset)(session, end) }
    })
}

fn settle_all() {
    guard((), || {
        if let Some(line) = followed() {
            line.settle();
        }
    });
}

#[cfg(test)]
mod tests;
