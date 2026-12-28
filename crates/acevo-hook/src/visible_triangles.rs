//! Puts a check of single triangles around the game's depth passes. A guess
//! goes before them, by what showed in the frame before, and a second look
//! behind them, against the depth so far. While the game records those
//! passes, each draw the check takes is recorded from the check's own lists,
//! the guess's part into the game's list and the second look's into one that
//! is told all the game tells its own. The main pass draws what both found.
//!
//! For a headset and for several screens a frame has a view for each, one
//! beside the other in one depth. Each has a check of its own.
//!
//! What a check needs is made by a thread of its own, so the game draws its
//! first frames as before.

mod card;
mod flow;
mod frame;
mod needs;
mod pieces;
mod plan;
mod read;
mod recorder;

use std::cell::RefCell;
use std::ffi::c_void;
use std::io;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{Builder, JoinHandle};

pub use card::{CardError, Shaders};
pub use plan::{Rest, Room, Totals, View};

#[cfg(feature = "software-gpu")]
pub(crate) use card::{Card, Values};
#[cfg(not(feature = "software-gpu"))]
use card::{Card, Values};
#[cfg(feature = "software-gpu")]
pub(crate) use frame::In;
#[cfg(feature = "software-gpu")]
pub(crate) use plan::{Place, Tables};

use crate::frame_end;
use crate::gpu_timer::com;
use crate::pass_draws::{self, Call, Draw, One, OneCall, StandIn, Stretch};
use crate::patch::{Cave, Image, PatchError, code, overwrite};
use acevo_sys::game::{self, PassPieces};
use card::Lists;
use flow::{Flow, Part, Places, Target};
use frame::Frame;
use pieces::{Exits, JUMP, STUB_LEN, stub};
use plan::VIEWS;

/// How many lists a frame has for the pieces of its passes, where the game
/// makes 48. Both eyes of a headset took up to 34 of those on 2026-12-26, and
/// four views have twice as many passes of their own.
const LISTS: u8 = 96;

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
    #[error("the lists of a frame went to the graphics card in parts")]
    Torn,
}

/// What became of the check, told on the game's own threads, so whoever
/// hears of it answers at once.
#[derive(Debug)]
pub enum News {
    /// It is in place for one more view and holds this many bytes on the card
    /// for it, without what the picture takes.
    Ready(u64),
    /// It has a part in this view of a frame.
    Draws(View),
    /// What it did in a view of a frame, some frames later.
    Did(Totals),
    /// It stays out of a view of a frame.
    Rests(Rest),
    /// The game draws all of a view from here on.
    Stopped(Stopped),
}

/// What hears of the check.
pub type Listener = fn(News);

/// Why the check is not in place.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Draws(#[from] pass_draws::InstallError),
    #[error("the mod does not know where this build of the game cuts its passes")]
    NotOnThisBuild,
    #[error(transparent)]
    Pieces(#[from] PatchError),
    #[error(transparent)]
    FrameEnd(#[from] frame_end::InstallError),
    #[error("the check is already installed")]
    AlreadyInstalled,
}

/// How far one view's own part of the card is.
enum Making {
    NotAsked,
    Asked(JoinHandle<Result<Card, CardError>>),
    Made(Card),
    /// It stays the game's own drawing for good. A card that was made stays
    /// alive, since a frame on its way may still read its lists.
    Stopped(Option<Card>),
}

/// What is kept for one view of a frame.
struct Kept {
    frame: Arc<Frame>,
    values: Values,
}

struct State {
    flow: Flow<Kept>,
    /// By the number of the view.
    making: [Making; VIEWS],
    /// The frames whose checks go to the card right now.
    going: Vec<Arc<Frame>>,
    /// The values of the last main pass it could have no part in.
    rested: u64,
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

/// Whether it draws what stands once whole for now.
static HOUSES_RESTING: AtomicBool = AtomicBool::new(false);

/// The same for houses and all else that stands once alone. It may change in
/// the middle of a frame, since a house one pass has checked and another has
/// not is drawn whole there.
pub fn rest_houses(resting: bool) {
    HOUSES_RESTING.store(resting, Ordering::Relaxed);
}

/// The stretch a thread records.
struct Own {
    frame: Arc<Frame>,
    /// The number of the check's own list that hears what the game's does, in
    /// a depth pass.
    echo: Option<usize>,
}

thread_local! {
    static OWN: RefCell<Option<Own>> = const { RefCell::new(None) };
}

/// Checks the build and every byte, then puts the check in place.
pub fn install(shaders: Shaders, listener: Listener) -> Result<(), InstallError> {
    let check = Check {
        shaders,
        listener,
        state: Mutex::new(State {
            flow: Flow::new(),
            making: [const { Making::NotAsked }; VIEWS],
            going: Vec::new(),
            rested: 0,
        }),
    };
    if CHECK.set(check).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NotOnThisBuild)?;
    let draws = image
        .stamp()
        .and_then(game::build)
        .and_then(|build| build.pass_draws.as_ref())
        .ok_or(InstallError::NotOnThisBuild)?;
    make_more_lists(image, &draws.pieces)?;
    cut_small_passes(image, &draws.pieces)?;
    frame_end::listen(|_| {
        if let Some(check) = CHECK.get() {
            check.frame_ends();
        }
    })?;
    pass_draws::stand_in(StandIn {
        enter,
        leave,
        draw,
        one,
        submit,
        submitted,
    })?;
    Ok(())
}

/// Checks every byte, then has the game ask the mod how a pass is cut.
fn cut_small_passes(image: Image, pieces: &PassPieces) -> Result<(), PatchError> {
    image.check(&[(pieces.run, pieces.bytes)])?;
    let range = pieces.asks_at..pieces.asks_at + pieces.asks_len;
    let asks = pieces.bytes.get(range).ok_or(PatchError::OutOfReach)?;
    let address = |rva: usize| image.address(rva).ok_or(PatchError::OutOfReach);
    let site = address(pieces.run + pieces.asks_at)?;
    let exits = Exits {
        uncut: address(pieces.uncut)?,
        counted: site + pieces.asks_len,
        taken: address(pieces.run + pieces.taken_at)?,
    };
    let cave = Cave::reserve(image, STUB_LEN)?;
    let code = stub(cave.address(), &exits).ok_or(PatchError::OutOfReach)?;
    cave.fill(&code)?;
    // a jump differs from a call in its first byte alone
    let [_, d0, d1, d2, d3] = code::call(site, cave.address()).ok_or(PatchError::OutOfReach)?;
    let mut with = vec![JUMP, d0, d1, d2, d3];
    with.resize(asks.len(), code::NOP);
    overwrite(image, pieces.run + pieces.asks_at, asks, &with)
}

/// Checks every byte, then has each renderer from here on make as many lists
/// for the pieces of a frame's passes. Once they are gone the game leaves a
/// pass in one piece, and the check has no part in it.
fn make_more_lists(image: Image, pieces: &PassPieces) -> Result<(), PatchError> {
    let places = pieces.lists.map(|(run, bytes, _)| (run, bytes));
    image.check(&places)?;
    for (run, bytes, number) in pieces.lists {
        let mut with = bytes.to_vec();
        *with.get_mut(number).ok_or(PatchError::OutOfReach)? = LISTS;
        overwrite(image, run, bytes, &with)?;
    }
    Ok(())
}

fn enter(stretch: &Stretch) -> Option<usize> {
    let own = CHECK.get().and_then(|check| check.stretch(stretch));
    let holder = own
        .as_ref()
        .and_then(|own| own.frame.echo_holder(own.echo?));
    OWN.set(own);
    holder
}

fn leave() {
    if let Some(Own {
        frame,
        echo: Some(echo),
    }) = OWN.take()
    {
        frame.close_echo(echo);
    }
}

fn draw(draw: &Draw, call: &Call) -> bool {
    OWN.with_borrow(|own| {
        own.as_ref().is_some_and(|own| match own.echo {
            Some(echo) => own.frame.draw_depth(draw, call, echo),
            None => own.frame.draw_main(draw, call),
        })
    })
}

fn one(one: &One, call: &OneCall) -> bool {
    if HOUSES_RESTING.load(Ordering::Relaxed) {
        return false;
    }
    OWN.with_borrow(|own| {
        own.as_ref().is_some_and(|own| match own.echo {
            Some(echo) => own.frame.draw_depth_alone(one, call, echo),
            None => own.frame.draw_main_alone(one, call),
        })
    })
}

fn submit(lists: &[usize]) -> Vec<(usize, *mut c_void)> {
    CHECK
        .get()
        .map_or_else(Vec::new, |check| check.submit(lists))
}

fn submitted(queue: *mut c_void) {
    if let Some(check) = CHECK.get() {
        check.submitted(queue);
    }
}

/// The lists of the check's own in the order they go, each with the one of
/// the game's it goes before.
fn placed(lists: Lists, places: Places) -> Vec<(usize, *mut c_void)> {
    let Lists { guess, look, carry } = lists;
    let look = look.into_iter().map(|list| (places.behind_depth, list));
    [(places.first, guess)]
        .into_iter()
        .chain(look)
        .chain([(places.main, carry)])
        .collect()
}

impl Check {
    /// Tells of what happened, with no lock held.
    fn tell(&self, news: impl IntoIterator<Item = News>) {
        for one in news {
            (self.listener)(one);
        }
    }

    /// A thread starts a stretch of a pass. Answers what its draws go into,
    /// or none where the game draws them itself.
    fn stretch(&self, stretch: &Stretch) -> Option<Own> {
        let part = Part::of(stretch.pass.kind)?;
        // what else goes into the list of a depth pass would be missing in the check's own
        if part.is_depth() && !stretch.opens {
            self.tell([News::Rests(Rest::SharedList)]);
            return None;
        }
        let depth = read::depth(stretch)?;
        let values = read::values(stretch)?;
        let kind = com::description(depth);
        let view = match View::of(&kind, stretch.pass.picture, stretch.view, stretch.both_eyes) {
            Ok(view) => view,
            Err(rest) => {
                // once a view is enough, and each has a main pass
                if part == Part::Main {
                    self.rests(values.pass, rest);
                }
                return None;
            }
        };
        let mut news = Vec::new();
        let frame = {
            // a panic while it was held leaves the drawing to the game
            let mut state = self.state.lock().ok()?;
            let State { flow, making, .. } = &mut *state;
            let making = making.get_mut(view.number)?;
            let taken = flow.is_taken(view.number) || RESTING.load(Ordering::Relaxed);
            let target = Target {
                view: view.number,
                texture: depth.addr(),
            };
            let kept = flow.stretch(part, (values.pass, target), stretch.list, || {
                let list = ptr::with_exposed_provenance_mut(stretch.list);
                let card = self.card(making, list, &mut news)?;
                if taken {
                    return None;
                }
                let (frame, totals) = card.open(view, depth, values.tables)?;
                if totals.is_some_and(|totals| totals.undone) {
                    stop(making, Stopped::Undone, &mut news);
                    return None;
                }
                news.extend(totals.map(News::Did));
                news.push(News::Draws(view));
                Some(Kept { frame, values })
            });
            kept.map(|kept| Arc::clone(&kept.frame))
        };
        self.tell(news);
        let frame = frame?;
        let echo = if part.is_depth() {
            Some(frame.open_echo()?)
        } else {
            None
        };
        Some(Own { frame, echo })
    }

    /// Tells once for each main pass that the check stays out of it, however
    /// many threads record it.
    fn rests(&self, pass: u64, rest: Rest) {
        let told = self.state.lock().map(|mut state| {
            let before = std::mem::replace(&mut state.rested, pass);
            before == pass
        });
        if matches!(told, Ok(false)) {
            self.tell([News::Rests(rest)]);
        }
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

    /// Lists go to the card. Answers the check's own among them.
    fn submit(&self, lists: &[usize]) -> Vec<(usize, *mut c_void)> {
        let mut news = Vec::new();
        let mut own = Vec::new();
        if let Ok(mut state) = self.state.lock() {
            let State {
                flow,
                making,
                going,
                ..
            } = &mut *state;
            for one in flow.submit(lists) {
                let Some(making) = making.get_mut(one.frame.frame.view.number) else {
                    continue;
                };
                // lists recorded before the check stopped still need it
                let (Making::Made(card) | Making::Stopped(Some(card))) = making else {
                    continue;
                };
                let recorded = match one.places {
                    Some(places) => card
                        .record(&one.frame.frame, &one.frame.values)
                        .map(|lists| lists.map(|lists| placed(lists, places)))
                        .map_err(Stopped::from),
                    None => Err(Stopped::Torn),
                };
                match recorded {
                    Ok(Some(lists)) => {
                        own.extend(lists);
                        going.push(one.frame.frame);
                    }
                    Ok(None) => {}
                    Err(why) => stop(making, why, &mut news),
                }
            }
        }
        self.tell(news);
        own
    }

    fn submitted(&self, queue: *mut c_void) {
        let mut news = Vec::new();
        if let Ok(mut state) = self.state.lock() {
            let State { making, going, .. } = &mut *state;
            for frame in going.drain(..) {
                let Some(making) = making.get_mut(frame.view.number) else {
                    continue;
                };
                if let Making::Made(card) | Making::Stopped(Some(card)) = &mut *making
                    && let Err(error) = card.sent(&frame, queue)
                {
                    stop(making, error.into(), &mut news);
                }
            }
        }
        self.tell(news);
    }

    fn frame_ends(&self) {
        if let Ok(mut state) = self.state.lock() {
            // whatever was kept for frames that never went is free again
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_s_lists_go_around_the_game_s_passes() {
        let list = ptr::without_provenance_mut;
        let lists = Lists {
            guess: list(1),
            look: vec![list(2), list(3), list(4)],
            carry: list(5),
        };
        let places = Places {
            first: 10,
            behind_depth: 14,
            main: 20,
        };
        let expected = [(10, 1), (14, 2), (14, 3), (14, 4), (20, 5)];
        assert_eq!(
            placed(lists, places),
            expected.map(|(before, own)| (before, list(own)))
        );
    }
}
