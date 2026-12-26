//! Puts a check of single triangles around the game's depth passes. A guess
//! goes before them, by what showed in the frame before, and a second look
//! behind them, against the depth so far. While the game records those
//! passes, each draw the check takes is recorded from the check's own lists,
//! the guess's part into the game's list and the second look's into one that
//! is told all the game tells its own. The main pass draws what both found.
//!
//! What the check needs is made by a thread of its own, so the game draws its
//! first frames as before.

mod card;
mod flow;
mod frame;
mod needs;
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
use card::Lists;
use flow::{Flow, Part, Places};
use frame::Frame;

/// How many frames the check stays out of once the card said it cannot tell
/// what shows, before it tries again.
const REST_FRAMES: u32 = 300;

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
    /// It is in place and holds this many bytes on the card, without what the
    /// picture takes.
    Ready(u64),
    /// What it did in a frame, some frames later.
    Did(Totals),
    /// It stays out of a frame.
    Rests(Rest),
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
struct Kept {
    frame: Arc<Frame>,
    values: Values,
}

struct State {
    flow: Flow<Kept>,
    making: Making,
    /// The frames whose checks go to the card right now.
    going: Vec<Arc<Frame>>,
    /// How many frames the check stays out of from here on.
    rests: u32,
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
            making: Making::NotAsked,
            going: Vec::new(),
            rests: 0,
            rested: 0,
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
            return None;
        }
        let picture = read::picture(stretch)?;
        let depth = read::depth(stretch)?;
        let values = read::values(stretch)?;
        if let Some(rest) = read::rests_for(&com::description(depth), picture) {
            // the depth passes have a second texture that is none of the picture's
            if part == Part::Main {
                self.rests(values.pass, rest);
            }
            return None;
        }
        let mut news = Vec::new();
        let frame = {
            // a panic while it was held leaves the drawing to the game
            let mut state = self.state.lock().ok()?;
            let State {
                flow,
                making,
                rests,
                ..
            } = &mut *state;
            let taken = flow.is_taken() || RESTING.load(Ordering::Relaxed);
            let pass = (values.pass, depth.addr());
            let kept = flow.stretch(part, pass, stretch.list, || {
                let list = ptr::with_exposed_provenance_mut(stretch.list);
                let card = self.card(making, list, &mut news)?;
                if taken {
                    return None;
                }
                if let Some(left) = rests.checked_sub(1) {
                    *rests = left;
                    return None;
                }
                let (frame, totals) = card.open(picture, depth)?;
                if totals.is_some_and(|totals| totals.undone) {
                    stop(making, Stopped::Undone, &mut news);
                    return None;
                }
                if totals.is_some_and(|totals| totals.rest.is_some()) {
                    *rests = REST_FRAMES;
                }
                news.extend(totals.map(News::Did));
                Some(Kept { frame, values })
            });
            kept.map(|kept| {
                // only the pass of what moves knows where the camera was a frame ago
                if part == Part::Moving {
                    kept.values = values;
                }
                Arc::clone(&kept.frame)
            })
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
                // lists recorded before the check stopped still need it
                let (Making::Made(card) | Making::Stopped(Some(card))) = making else {
                    break;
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
