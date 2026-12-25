//! Puts a check of single triangles between the game's depth pass and its
//! main one. While the game records its main pass, each draw the check takes
//! is recorded from the check's own lists. As the frame's lists go to the
//! card, the check itself goes right before the first of them.
//!
//! What the check needs is made by a thread of its own, so the game draws its
//! first frames as before.

mod card;
mod flow;
mod needs;
mod plan;

use std::cell::RefCell;
use std::ffi::c_void;
use std::io;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{Builder, JoinHandle};

use acevo_sys::game::layout;

pub use card::{CardError, Shaders};
pub use plan::{Rest, Room, Totals};

#[cfg(feature = "software-gpu")]
pub(crate) use card::{Card, Values};
#[cfg(not(feature = "software-gpu"))]
use card::{Card, Values};
#[cfg(feature = "software-gpu")]
pub(crate) use plan::Place;

use crate::frame_end;
use crate::gpu_timer::com;
use crate::pass_draws::{self, Call, Draw, StandIn, Stretch};
use crate::process::{read_counts, read_pointer, read_words};
use card::Frame;
use flow::Flow;

/// The game's number for its main pass.
const MAIN: u32 = 10;

/// Why the game draws every triangle again.
#[derive(Debug, thiserror::Error)]
pub enum Stopped {
    #[error(transparent)]
    Card(#[from] CardError),
    #[error("no thread could be started for the check, {0}")]
    NoThread(#[from] io::Error),
    #[error("the thread that makes what the check needs broke off")]
    BrokeOff,
    #[error("the graphics driver leaves out the check's work")]
    Undone,
}

/// What became of the check, told on the game's own threads, so whoever
/// hears of it answers at once.
#[derive(Debug)]
pub enum News {
    /// It is in place and holds this many bytes on the card, without the
    /// levels of the depth.
    Ready(u64),
    /// What it did in a frame, some frames later.
    Did(Totals),
    Stopped(Stopped),
}

/// What hears of the check.
pub type Listener = fn(News);

/// Why the check is not in place.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Draws(#[from] pass_draws::InstallError),
    #[error(transparent)]
    FrameEnd(#[from] frame_end::InstallError),
    #[error("the check is already installed")]
    AlreadyInstalled,
}

/// How far the check's own part of the card is.
enum Making {
    NotAsked,
    Asked(JoinHandle<Result<Card, CardError>>),
    Made(Card),
    /// It stays the game's own drawing for good. A card that was made stays
    /// alive, since a frame on its way may still read its lists.
    Stopped(Option<Card>),
}

/// What is kept for one frame.
#[derive(Clone)]
struct Kept {
    frame: Arc<Frame>,
    values: Values,
}

struct State {
    flow: Flow<Kept>,
    making: Making,
    /// The frame whose check goes to the card right now.
    going: Option<Arc<Frame>>,
}

struct Check {
    shaders: Shaders,
    listener: Listener,
    /// Taken for a moment as a thread starts a stretch, as lists go to the
    /// card and as a frame ends, never at a draw and never across a call of
    /// the game's.
    state: Mutex<State>,
}

/// Set before any call reaches the mod.
static CHECK: OnceLock<Check> = OnceLock::new();

/// Whether the game draws every triangle itself for now.
static RESTING: AtomicBool = AtomicBool::new(false);

/// Has the game draw every triangle itself from the next frame on, or the
/// check go on. A development build holds the two against each other.
pub fn rest(resting: bool) {
    RESTING.store(resting, Ordering::Relaxed);
}

thread_local! {
    /// The frame whose main pass this thread records.
    static OWN: RefCell<Option<Arc<Frame>>> = const { RefCell::new(None) };
}

/// Checks the build and every byte, then puts the check in place.
pub fn install(shaders: Shaders, listener: Listener) -> Result<(), InstallError> {
    let check = Check {
        shaders,
        listener,
        state: Mutex::new(State {
            flow: Flow::new(),
            making: Making::NotAsked,
            going: None,
        }),
    };
    if CHECK.set(check).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    frame_end::listen(|_| {
        if let Some(check) = CHECK.get() {
            check.frame_ends();
        }
    })?;
    pass_draws::stand_in(StandIn {
        enter,
        leave,
        draw,
        submit,
        submitted,
    })?;
    Ok(())
}

fn enter(stretch: &Stretch) {
    let own = CHECK.get().and_then(|check| check.stretch(stretch));
    OWN.set(own);
}

fn leave() {
    OWN.set(None);
}

fn draw(draw: &Draw, call: &Call) -> bool {
    OWN.with_borrow(|own| own.as_ref().is_some_and(|frame| frame.draw(draw, call)))
}

fn submit(lists: &[usize]) -> Option<(usize, *mut c_void)> {
    CHECK.get()?.submit(lists)
}

fn submitted(queue: *mut c_void) {
    if let Some(check) = CHECK.get() {
        check.submitted(queue);
    }
}

impl Check {
    /// Tells of what happened, with no lock held.
    fn tell(&self, news: impl IntoIterator<Item = News>) {
        for one in news {
            (self.listener)(one);
        }
    }

    /// A thread starts a stretch of a pass. Answers the frame whose lists its
    /// draws go into, or none where the game draws them itself.
    fn stretch(&self, stretch: &Stretch) -> Option<Arc<Frame>> {
        if stretch.pass.kind != MAIN {
            return None;
        }
        let picture = picture(stretch)?;
        let values = values(stretch)?;
        let mut news = Vec::new();
        let kept = {
            // a panic while it was held leaves the drawing to the game
            let mut state = self.state.lock().ok()?;
            let State { flow, making, .. } = &mut *state;
            let taken = flow.is_taken() || RESTING.load(Ordering::Relaxed);
            flow.stretch(values.pass, stretch.list, || {
                let list = ptr::with_exposed_provenance_mut(stretch.list);
                let card = self.card(making, list, &mut news)?;
                let (frame, totals) = if taken { None } else { card.open(picture) }?;
                if totals.is_some_and(|totals| totals.undone) {
                    stop(making, Stopped::Undone, &mut news);
                    return None;
                }
                news.extend(totals.map(News::Did));
                Some(Kept { frame, values })
            })
        };
        self.tell(news);
        kept.map(|kept| kept.frame)
    }

    /// The card's part, asked for the first time and taken once it is made.
    fn card<'a>(
        &self,
        making: &'a mut Making,
        list: *mut c_void,
        news: &mut Vec<News>,
    ) -> Option<&'a mut Card> {
        match making {
            Making::NotAsked => {
                let shaders = self.shaders;
                let device = com::device_of(list)?;
                let made = Builder::new()
                    .name("acevo visible triangles".to_owned())
                    .spawn(move || Card::on(device, &shaders, Room::SHIPPED));
                match made {
                    Ok(made) => *making = Making::Asked(made),
                    Err(error) => stop(making, error.into(), news),
                }
            }
            Making::Asked(made) if made.is_finished() => {
                let Making::Asked(made) = std::mem::replace(making, Making::Stopped(None)) else {
                    return None;
                };
                // it is over, so this waits for nothing
                match made.join() {
                    Ok(Ok(card)) => {
                        news.push(News::Ready(card.bytes()));
                        *making = Making::Made(card);
                    }
                    Ok(Err(error)) => stop(making, error.into(), news),
                    Err(_) => stop(making, Stopped::BrokeOff, news),
                }
            }
            Making::Asked(_) | Making::Made(_) | Making::Stopped(_) => {}
        }
        match making {
            Making::Made(card) => Some(card),
            Making::NotAsked | Making::Asked(_) | Making::Stopped(_) => None,
        }
    }

    /// Lists go to the card. Answers the check's own and which of them it has
    /// to go before.
    fn submit(&self, lists: &[usize]) -> Option<(usize, *mut c_void)> {
        let mut news = Vec::new();
        let own = {
            let mut state = self.state.lock().ok()?;
            let State {
                flow,
                making,
                going,
            } = &mut *state;
            let mut first = None;
            while let Some(one) = flow.submit(lists) {
                first = first.or(one.frame.map(|kept| (one.first, kept)));
            }
            let (place, kept) = first?;
            // lists recorded before the check stopped still need it
            let (Making::Made(card) | Making::Stopped(Some(card))) = making else {
                return None;
            };
            match card.record(&kept.frame, &kept.values) {
                Ok(list) => list.map(|list| {
                    *going = Some(kept.frame);
                    (place, list)
                }),
                Err(error) => {
                    stop(making, error.into(), &mut news);
                    None
                }
            }
        };
        self.tell(news);
        own
    }

    fn submitted(&self, queue: *mut c_void) {
        let mut news = Vec::new();
        if let Ok(mut state) = self.state.lock() {
            let State { making, going, .. } = &mut *state;
            if let (Some(frame), Making::Made(card) | Making::Stopped(Some(card))) =
                (going.take(), &mut *making)
                && let Err(error) = card.sent(&frame, queue)
            {
                stop(making, error.into(), &mut news);
            }
        }
        self.tell(news);
    }

    fn frame_ends(&self) {
        if let Ok(mut state) = self.state.lock() {
            // whatever was kept for passes that never went is free again
            drop(state.flow.frame_ends());
        }
    }
}

/// Leaves the drawing to the game from the next frame on.
fn stop(making: &mut Making, why: Stopped, news: &mut Vec<News>) {
    let card = match std::mem::replace(making, Making::Stopped(None)) {
        Making::Made(card) => Some(card),
        Making::Stopped(card) => card,
        Making::NotAsked | Making::Asked(_) => None,
    };
    *making = Making::Stopped(card);
    news.push(News::Stopped(why));
}

/// The size of the picture the pass draws into, where it draws into all of it.
fn picture(stretch: &Stretch) -> Option<[u32; 2]> {
    let [left, top, right, bottom] = stretch.pass.picture;
    if left != 0 || top != 0 {
        return None;
    }
    Some([u32::try_from(right).ok()?, u32::try_from(bottom).ok()?])
}

/// What the game is about to hand the card for the pass.
fn values(stretch: &Stretch) -> Option<Values> {
    let own = |at: usize| Some(read_words::<1>(stretch.values.checked_add(at)?)?[0]);
    let shared = read_pointer(stretch.renderer.checked_add(layout::RENDERER_SHARED)?)?;
    let heap = shared.checked_add(layout::SHARED_HEAP)?;
    let of_heap = |at: usize| Some(read_words::<1>(heap.checked_add(at)?)?[0]);
    let [first] = read_counts::<1>(shared.checked_add(layout::SHARED_TEXTURES)?)?;
    let direct = read_pointer(heap.checked_add(layout::HEAP_DIRECT)?)?;
    let textures = u64::from(first)
        .checked_mul(of_heap(layout::HEAP_STEP)?)?
        .checked_add(of_heap(layout::HEAP_START)?)?;
    let values = Values {
        frame: own(layout::VALUES_FRAME)?,
        pass: own(layout::VALUES_PASS)?,
        things: own(layout::VALUES_THINGS)?,
        textures,
        heap: ptr::with_exposed_provenance_mut(direct),
    };
    let sound = values.frame != 0
        && values.pass != 0
        && values.things != 0
        && i32::try_from(first).is_ok()
        && direct != 0;
    sound.then_some(values)
}
