//! Keeps what stands still in the pictures of the sun's shadows, at each
//! known build's own spots (BUILD-051). The game draws every picture anew in
//! every frame. Here the mod has one of its own beside each of the game's. A
//! feature says which of them are drawn anew. In the others the game draws
//! only what moves, and the kept picture goes on top of it.
//!
//! A kept picture is right only with the place it was drawn from. One call of
//! the game's works out all of that, so an old place given back there reaches
//! the pass, its culling and the lighting alike.

mod card;
mod part;
mod place;
#[cfg(feature = "software-gpu")]
pub mod rehearsal;

use std::cell::RefCell;
use std::ffi::c_void;
use std::io;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::thread::{Builder, JoinHandle};
use std::time::{Duration, Instant};

use acevo_sys::game::{self, SunShadows, layout};

pub use card::{CardError, Shaders};

#[cfg(not(feature = "software-gpu"))]
use card::{Card, Room};
#[cfg(feature = "software-gpu")]
pub(crate) use card::{Card, Room, pipeline as depth_pipeline};
#[cfg(feature = "software-gpu")]
pub(crate) use part::{Counted, Part, Step};
#[cfg(not(feature = "software-gpu"))]
use part::{Counted, Part, Step};

use crate::gpu_timer::com;
use crate::guard::guard;
use crate::pass_draws::{self, Parting, Piece, Stretch, take_over};
use crate::patch::{Cave, Image, PatchError, code, redirect_call};
use place::{Kept, Lies, Space};

/// The most pictures the game's texture has room for.
const MOST: usize = 4;

/// The largest picture that is kept, in texels a side. To put a larger one
/// back costs the card more than it saves.
const LARGEST: f32 = 2048.0;

/// How much more of the distance a picture is drawn for than it serves, so
/// the camera can move on before its box is too small.
const SPARE: f32 = 1.04;

/// How many frames a card that is no longer used stays alive, since a frame
/// on its way may still read its pictures.
const LINGERS: u32 = 16;

/// What the mod knows as a picture is placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Which one it is, the nearest first, and how many there are.
    pub picture: usize,
    pub pictures: usize,
    /// The time since the first picture of all.
    pub at: Duration,
    /// The picture that is kept, if there is one.
    pub held: Option<Held>,
    /// Whether the mod's own pictures are there and fit the game's. Where
    /// they are not, the answer counts for nothing.
    pub ready: bool,
    /// Whether a test holds the game's own way against the feature's.
    pub rests: bool,
}

/// A picture that is kept, as it looks from this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub age: Duration,
    /// Whether its box still holds the one the game would draw now.
    pub inside: bool,
    /// How far the light has turned since, in degrees.
    pub turned: f64,
}

/// What becomes of a picture in this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The game draws all of it, as it always did.
    Game,
    /// All that stands still is drawn anew and kept.
    Anew,
    /// The kept one is used.
    Keep,
}

/// What a feature answers and hears, on the game's own threads, each at
/// once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// Asked for each picture of a frame, the nearest first.
    pub choose: fn(&Look) -> Choice,
    pub news: fn(News),
}

/// What became of the mod's own pictures.
#[derive(Debug)]
pub enum News {
    /// They are there.
    Ready {
        pictures: u32,
        size: u32,
        bytes: u64,
    },
    /// The game has its own way while this is so.
    Unfit(Unfit),
    /// The game has its own way from here on.
    Stopped(Stopped),
}

/// Why the pictures of a frame cannot be kept.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum Unfit {
    #[error("the game draws for {0} eyes")]
    Eyes(i32),
    #[error("the pictures have {0} texels a side")]
    Size(f32),
    #[error("there are more than {MOST} pictures")]
    Pictures,
    #[error("the light's own space is not what the mod knows")]
    Space,
    #[error("a picture shares its list with something else")]
    SharedList,
}

/// Why the game has its own way for good.
#[derive(Debug, thiserror::Error)]
pub enum Stopped {
    #[error(transparent)]
    Card(#[from] CardError),
    #[error("no thread could be started to make the pictures, {0}")]
    NoThread(#[from] io::Error),
    #[error("the thread that makes the pictures broke off")]
    BrokeOff,
}

/// Why the shadows are drawn anew in every frame.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know how {0} places its shadows")]
    NotOnThisBuild(&'static str),
    #[error("the shadows are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
    #[error(transparent)]
    Draws(#[from] pass_draws::InstallError),
}

/// Works out where a picture lies. Its first four values are a list of
/// views, how many eyes there are, a place to lie around where there is one,
/// and the sun's direction.
type PlaceIt = unsafe extern "system-unwind" fn(
    views: usize,
    eyes: i32,
    around: usize,
    sun: usize,
    size: f32,
    share: f32,
    share_before: f32,
    blend: f32,
    nearest: f32,
    farthest: f32,
    space: usize,
    depth: f32,
    view: usize,
    second: usize,
    third: usize,
    whole: usize,
    least: usize,
    greatest: usize,
    distance: usize,
    scale: usize,
    offset: usize,
);

/// The same with the picture's number above the eyes.
type Placed = unsafe extern "system-unwind" fn(
    views: usize,
    eyes_and_picture: u64,
    around: usize,
    sun: usize,
    size: f32,
    share: f32,
    share_before: f32,
    blend: f32,
    nearest: f32,
    farthest: f32,
    space: usize,
    depth: f32,
    view: usize,
    second: usize,
    third: usize,
    whole: usize,
    least: usize,
    greatest: usize,
    distance: usize,
    scale: usize,
    offset: usize,
);

/// Fills the numbers the card culls a pass by.
type Cull = unsafe extern "system-unwind" fn(
    renderer: usize,
    pass: usize,
    third: usize,
    numbers: usize,
) -> usize;

struct Installed {
    place: PlaceIt,
    cull: Cull,
    shaders: Shaders,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether a test asks for the game's own way.
static RESTS: AtomicBool = AtomicBool::new(false);

/// The time all pictures' ages count from.
static START: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Taken for a moment as a picture is placed, as a thread starts or ends a
/// stretch of its pass and as lists go to the card, never across a call of
/// the game's.
static STATE: Mutex<State> = Mutex::new(State::new());

/// What the game's function answers but for the scale and the offset, which
/// change from frame to frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Answers {
    matrices: [[f32; 16]; 4],
    corners: [[f32; 3]; 2],
}

/// A picture of the mod's own.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    kept: Kept,
    answers: Answers,
    at: Duration,
}

#[derive(Clone, Copy, Debug)]
struct Picture {
    choice: Choice,
    drawn: Option<Drawn>,
    /// The list with the end of the pass that drew it anew, and whether that
    /// went to the card.
    list: Option<usize>,
    sent: bool,
}

/// How far the mod's part of the card is.
enum Making {
    NotAsked,
    Asked(JoinHandle<Result<Card, CardError>>),
    Made(Arc<Card>),
    Stopped,
}

struct State {
    pictures: [Picture; MOST],
    making: Making,
    /// Cards that are no longer used, each with the frames it still stays.
    old: Vec<(Arc<Card>, u32)>,
    /// How many pictures the last whole frame had and how large the largest
    /// was, and the same of this frame so far.
    room: Room,
    so_far: Room,
}

/// A stretch of a shadow picture's pass this thread records.
struct Own {
    card: Arc<Card>,
    part: Part,
    picture: usize,
    list: *mut c_void,
    /// The view of the game's own picture.
    view: usize,
}

thread_local! {
    static OWN: RefCell<Option<Own>> = const { RefCell::new(None) };
}

impl State {
    const fn new() -> State {
        const NONE: Picture = Picture {
            choice: Choice::Game,
            drawn: None,
            list: None,
            sent: false,
        };
        const NO_ROOM: Room = Room {
            pictures: 0,
            size: 0,
        };
        State {
            pictures: [NONE; MOST],
            making: Making::NotAsked,
            old: Vec::new(),
            room: NO_ROOM,
            so_far: NO_ROOM,
        }
    }

    /// The nearest picture is placed, so a frame begins.
    fn frame_begins(&mut self) {
        let room = std::mem::replace(
            &mut self.so_far,
            Room {
                pictures: 0,
                size: 0,
            },
        );
        self.old.retain_mut(|(_, stays)| {
            *stays = stays.saturating_sub(1);
            *stays > 0
        });
        for picture in &mut self.pictures {
            // one that never reached the card holds nothing
            if picture.choice == Choice::Anew && !picture.sent {
                picture.drawn = None;
            }
            picture.choice = Choice::Game;
            picture.list = None;
            picture.sent = false;
        }
        if room != self.room {
            self.room = room;
            for picture in &mut self.pictures {
                picture.drawn = None;
            }
            match std::mem::replace(&mut self.making, Making::NotAsked) {
                Making::Made(card) => self.old.push((card, LINGERS)),
                Making::Stopped => self.making = Making::Stopped,
                // one that is still being made has the old room and is dropped once it is there
                asked @ Making::Asked(_) => self.making = asked,
                Making::NotAsked => {}
            }
        }
    }

    /// The card with room for all pictures of the last frame, taken once it
    /// is made.
    fn card(&mut self, news: &mut Vec<News>) -> Option<Arc<Card>> {
        if let Making::Asked(made) = &self.making
            && made.is_finished()
            && let Making::Asked(made) = std::mem::replace(&mut self.making, Making::Stopped)
        {
            // it is over, so this waits for nothing
            match made.join() {
                Ok(Ok(card)) if card.room() == self.room => {
                    news.push(News::Ready {
                        pictures: card.room().pictures,
                        size: card.room().size,
                        bytes: card.bytes(),
                    });
                    self.making = Making::Made(Arc::new(card));
                }
                Ok(Ok(_)) => self.making = Making::NotAsked,
                Ok(Err(error)) => news.push(News::Stopped(error.into())),
                Err(_) => news.push(News::Stopped(Stopped::BrokeOff)),
            }
        }
        match &self.making {
            Making::Made(card) => Some(Arc::clone(card)),
            Making::NotAsked | Making::Asked(_) | Making::Stopped => None,
        }
    }

    /// Has the pictures made on a thread of its own, from the first list
    /// that shows the device.
    fn ask(&mut self, shaders: Shaders, list: usize, news: &mut Vec<News>) {
        let room = self.room;
        // the first frame knows no room yet, and no picture that fits leaves none
        if !matches!(self.making, Making::NotAsked) || room.size == 0 {
            return;
        }
        let Some(device) = com::device_of(ptr::with_exposed_provenance_mut(list)) else {
            return;
        };
        let made = Builder::new()
            .name("acevo still shadows".to_owned())
            .spawn(move || Card::on(&device, &shaders, room));
        match made {
            Ok(made) => self.making = Making::Asked(made),
            Err(error) => {
                self.making = Making::Stopped;
                news.push(News::Stopped(error.into()));
            }
        }
    }
}

/// Whether a picture of this size is kept, and how many texels a side it has.
fn fits(picture: usize, eyes: i32, size: f32) -> Result<u32, Unfit> {
    if picture >= MOST {
        return Err(Unfit::Pictures);
    }
    if eyes != 1 {
        return Err(Unfit::Eyes(eyes));
    }
    let whole = (1.0..=LARGEST).contains(&size) && size.fract() == 0.0;
    if !whole {
        return Err(Unfit::Size(size));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole number up to 2,048"
    )]
    Ok(size as u32)
}

/// Checks the build and every byte, then asks `policy` for each picture of
/// each frame.
pub fn install(shaders: Shaders, policy: Policy) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let shadows = build
        .sun_shadows
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, shadows)?;
    let address = |at: usize| image.address(at).ok_or(PatchError::OutOfReach);
    let installed = Installed {
        // SAFETY: the start of the game's function, whose bytes are checked above, and which the call above hands these 21 values.
        place: unsafe { std::mem::transmute::<usize, PlaceIt>(address(shadows.placing)?) },
        // SAFETY: as above, with the four values its three callers hand it.
        cull: unsafe { std::mem::transmute::<usize, Cull>(address(shadows.cull.function)?) },
        shaders,
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    pass_draws::part(Parting {
        starts,
        targets,
        counted,
        single,
        ends,
        sent,
    })?;
    let (placed, culled): (Placed, Cull) = (on_place, on_cull);
    take_over(image, &shadows.cull, culled as usize)?;
    let code = stub(placed as usize);
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(&code)?;
    let spot = &shadows.place;
    let call = spot
        .run
        .checked_add(spot.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, spot.thunk, cave.address())?;
    Ok(())
}

fn check(image: Image, shadows: &SunShadows) -> Result<(), PatchError> {
    image.check(&shadows.values)?;
    for (at, bytes) in &shadows.kinds {
        image.check(&[(*at, bytes)])?;
    }
    image.check(&[
        (shadows.place.run, shadows.place.bytes),
        (shadows.place.thunk, &shadows.place_thunk_bytes),
        (shadows.placing, &shadows.placing_bytes),
        (shadows.number, &shadows.number_bytes),
        (shadows.cull.at, &shadows.cull.jump),
        (shadows.cull.function, shadows.cull.bytes),
        (shadows.unseen, &shadows.unseen_bytes),
    ])
}

/// The game holds the picture's number in `edi` at the call. The number of
/// eyes takes the lower half of `rdx`, so it goes into the upper one.
fn stub(ours: usize) -> Vec<u8> {
    // mov r10d,edi and shl r10,32 and or rdx,r10
    let mut code = vec![0x41, 0x89, 0xFA, 0x49, 0xC1, 0xE2, 0x20, 0x4C, 0x09, 0xD2];
    code.extend(code::jump(ours));
    code
}

/// Has the game draw its shadows by itself, or the feature's way again, for
/// a test that holds one against the other.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

fn tell(news: Vec<News>) {
    if let Some(installed) = INSTALLED.get() {
        for one in news {
            (installed.policy.news)(one);
        }
    }
}

/// The places on the game's stack its function answers into.
#[derive(Clone, Copy)]
struct Places {
    matrices: [usize; 4],
    corners: [usize; 2],
    distance: usize,
    scale: usize,
    offset: usize,
}

impl Places {
    /// # Safety
    ///
    /// The game's function has just answered into all of them.
    unsafe fn answers(&self) -> Answers {
        // SAFETY: as the caller vouches, sixteen floats each.
        let matrices = self.matrices.map(|at| unsafe { read(at) });
        // SAFETY: as above, three floats each.
        let corners = self.corners.map(|at| unsafe { read(at) });
        Answers { matrices, corners }
    }

    /// # Safety
    ///
    /// As for [`Places::answers`].
    unsafe fn lies(&self) -> Lies {
        Lies {
            // SAFETY: as the caller vouches, four floats of which the last says nothing.
            scale: unsafe { read(self.scale) },
            // SAFETY: as above.
            offset: unsafe { read(self.offset) },
        }
    }

    /// Answers in the game's place, with where the picture lies in this
    /// frame's space.
    ///
    /// # Safety
    ///
    /// The places are the game's own for these answers, and no other thread
    /// looks at them yet.
    unsafe fn give(&self, answers: &Answers, lies: &Lies) {
        for (at, matrix) in self.matrices.iter().zip(answers.matrices) {
            // SAFETY: as the caller vouches.
            unsafe { write(*at, matrix) };
        }
        for (at, corner) in self.corners.iter().zip(answers.corners) {
            // SAFETY: as above.
            unsafe { write(*at, corner) };
        }
        // SAFETY: as above, and the fourth float of each stays the game's.
        unsafe { write(self.scale, lies.scale) };
        // SAFETY: as above.
        unsafe { write(self.offset, lies.offset) };
    }
}

/// # Safety
///
/// `at` is the place of a `T` that is written and that nobody changes.
unsafe fn read<T>(at: usize) -> T {
    // SAFETY: as the caller vouches.
    unsafe { ptr::with_exposed_provenance::<T>(at).read_unaligned() }
}

/// # Safety
///
/// `at` is the place of a `T` that nobody else looks at meanwhile.
unsafe fn write<T>(at: usize, value: T) {
    // SAFETY: as the caller vouches.
    unsafe { ptr::with_exposed_provenance_mut::<T>(at).write_unaligned(value) };
}

/// The game works out where a picture of a frame lies, one after another on
/// one thread.
unsafe extern "system-unwind" fn on_place(
    views: usize,
    eyes_and_picture: u64,
    around: usize,
    sun: usize,
    size: f32,
    share: f32,
    share_before: f32,
    blend: f32,
    nearest: f32,
    farthest: f32,
    space: usize,
    depth: f32,
    view: usize,
    second: usize,
    third: usize,
    whole: usize,
    least: usize,
    greatest: usize,
    distance: usize,
    scale: usize,
    offset: usize,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    let [e0, e1, e2, e3, p0, p1, p2, p3] = eyes_and_picture.to_le_bytes();
    let eyes = i32::from_le_bytes([e0, e1, e2, e3]);
    let picture = usize::try_from(u32::from_le_bytes([p0, p1, p2, p3])).unwrap_or(MOST);
    let place = |share: f32| {
        // SAFETY: the game's own function with the values the game passed, but for how much of the distance the picture is for, which is a number of its own.
        unsafe {
            (installed.place)(
                views,
                eyes,
                around,
                sun,
                size,
                share,
                share_before,
                blend,
                nearest,
                farthest,
                space,
                depth,
                view,
                second,
                third,
                whole,
                least,
                greatest,
                distance,
                scale,
                offset,
            );
        }
    };
    place(share);
    let places = Places {
        matrices: [view, second, third, whole],
        corners: [least, greatest],
        distance,
        scale,
        offset,
    };
    // SAFETY: the game has laid the shared space down before it placed the first picture.
    let space: [f32; 16] = unsafe { read(space) };
    // SAFETY: the game's function has just answered into the places it was given.
    let now = unsafe { places.lies() };
    let decided = guard(Decided::Game, || {
        decide(installed, picture, fits(picture, eyes, size), &space, &now)
    });
    match decided {
        Decided::Game => {}
        Decided::Keep(kept) => {
            let (answers, lies) = &*kept;
            // SAFETY: the game looks at the answers once this returns.
            unsafe { places.give(answers, lies) };
        }
        Decided::Anew(space) => {
            // the picture serves as far as it would, whatever it holds
            // SAFETY: as above, one float.
            let serves: f32 = unsafe { read(places.distance) };
            place(share * SPARE);
            // SAFETY: as above.
            unsafe { write(places.distance, serves) };
            // SAFETY: the function has answered once more.
            let answers = unsafe { places.answers() };
            // SAFETY: as above.
            let lies = unsafe { places.lies() };
            guard((), || keep(picture, &space, &answers, &lies));
        }
    }
}

/// What becomes of a picture, with what that takes.
enum Decided {
    Game,
    Keep(Box<(Answers, Lies)>),
    Anew(Space),
}

fn decide(
    installed: &Installed,
    picture: usize,
    fits: Result<u32, Unfit>,
    space: &[f32; 16],
    now: &Lies,
) -> Decided {
    let at = START.elapsed();
    let mut news = Vec::new();
    let space = Space::of(space);
    let look = {
        let Ok(mut state) = STATE.lock() else {
            return Decided::Game;
        };
        if picture == 0 {
            state.frame_begins();
        }
        let size = match (&fits, space) {
            (Err(why), _) => {
                news.push(News::Unfit(*why));
                None
            }
            (Ok(_), None) => {
                news.push(News::Unfit(Unfit::Space));
                None
            }
            (Ok(size), Some(_)) => Some(*size),
        };
        state.so_far = Room {
            pictures: u32::try_from(picture + 1).unwrap_or_default(),
            size: state.so_far.size.max(size.unwrap_or_default()),
        };
        let room = state.room;
        let ready = size.is_some_and(|size| size <= room.size)
            && u32::try_from(picture).is_ok_and(|picture| picture < room.pictures)
            && state.card(&mut news).is_some();
        let drawn = state.pictures.get(picture).and_then(|own| own.drawn);
        Look {
            picture,
            pictures: usize::try_from(room.pictures).unwrap_or_default(),
            at,
            held: drawn.zip(space).map(|(drawn, space)| Held {
                age: at.saturating_sub(drawn.at),
                inside: drawn.kept.holds(&space, now),
                turned: drawn.kept.turned(&space),
            }),
            ready,
            rests: RESTS.load(Ordering::Relaxed),
        }
    };
    let choice = (installed.policy.choose)(&look);
    tell(news);
    let (true, Some(space), Ok(mut state)) = (look.ready, space, STATE.lock()) else {
        return Decided::Game;
    };
    let Some(own) = state.pictures.get_mut(picture) else {
        return Decided::Game;
    };
    let decided = match (choice, own.drawn) {
        (Choice::Keep, Some(drawn)) => {
            Decided::Keep(Box::new((drawn.answers, drawn.kept.in_space(&space))))
        }
        (Choice::Anew, _) => Decided::Anew(space),
        (Choice::Game, _) | (Choice::Keep, None) => {
            // what the game draws by itself is not in the mod's picture
            own.drawn = None;
            return Decided::Game;
        }
    };
    own.choice = choice;
    decided
}

/// Remembers a picture as it was placed to be drawn anew.
fn keep(picture: usize, space: &Space, answers: &Answers, lies: &Lies) {
    let at = START.elapsed();
    if let Ok(mut state) = STATE.lock()
        && let Some(own) = state.pictures.get_mut(picture)
    {
        own.drawn = Kept::of(space, lies).map(|kept| Drawn {
            kept,
            answers: *answers,
            at,
        });
    }
}

/// The number of the picture a pass of this kind draws, where it is one of
/// the sun's shadows.
fn picture_of(kind: u32, number: i32) -> Option<usize> {
    layout::PASS_KINDS_OF_SHADOWS
        .contains(&kind)
        .then(|| usize::try_from(number).ok())?
        .filter(|&number| number < MOST)
}

/// The game fills the numbers the card culls a pass by.
unsafe extern "system-unwind" fn on_cull(
    renderer: usize,
    pass: usize,
    third: usize,
    numbers: usize,
) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return 0;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    let answer = unsafe { (installed.cull)(renderer, pass, third, numbers) };
    // SAFETY: the function above has read the pass's kind at the same place.
    let kind: u32 = unsafe { read(pass.wrapping_add(layout::PASS_KIND)) };
    // SAFETY: as above, for the picture's number.
    let number: i32 = unsafe { read(pass.wrapping_add(layout::PASS_SHADOW)) };
    let own = guard(false, || {
        let choice = picture_of(kind, number).and_then(|picture| {
            let state = STATE.lock().ok()?;
            state.pictures.get(picture).map(|own| own.choice)
        });
        matches!(choice, Some(Choice::Anew | Choice::Keep))
    });
    if own {
        // SAFETY: the function above has written the switch at the same place, for this thread to hand on.
        unsafe { write(numbers.wrapping_add(layout::CULL_UNSEEN), 0_u32) };
    }
    answer
}

/// A thread starts a stretch of a pass.
fn starts(stretch: &Stretch, piece: Piece) {
    let own = picture_of(stretch.pass.kind, piece.shadow)
        .and_then(|picture| stretch_of(picture, stretch, piece));
    OWN.set(own);
}

fn stretch_of(picture: usize, stretch: &Stretch, piece: Piece) -> Option<Own> {
    let installed = INSTALLED.get()?;
    let mut news = Vec::new();
    let own = {
        let mut state = STATE.lock().ok()?;
        state.ask(installed.shaders, stretch.list, &mut news);
        let card = state.card(&mut news);
        let kept = state.pictures.get_mut(picture)?;
        match (kept.choice, card) {
            (Choice::Game, _) | (_, None) => None,
            // the game draws all of it, from the same place
            (Choice::Anew | Choice::Keep, Some(_)) if !piece.ends_list => {
                news.push(News::Unfit(Unfit::SharedList));
                kept.drawn = None;
                None
            }
            (choice @ (Choice::Anew | Choice::Keep), Some(card)) => Some(Own {
                card,
                part: Part::new(choice == Choice::Anew, piece.first, piece.last),
                picture,
                list: ptr::with_exposed_provenance_mut(stretch.list),
                view: 0,
            }),
        }
    };
    tell(news);
    own
}

impl Own {
    fn take(&self, step: Option<Step>) {
        if let (Some(step), Ok(picture)) = (step, u32::try_from(self.picture)) {
            self.card.step(self.list, step, picture, self.view);
        }
    }
}

/// The game has told the list where to draw.
fn targets(view: usize) {
    OWN.with_borrow_mut(|own| {
        // without a view there is nothing to put a kept picture into
        if let Some(own) = own.as_mut().filter(|_| view != 0) {
            own.view = view;
            let step = own.part.targets();
            own.take(step);
        }
    });
}

/// A draw of what stands still comes. Answers whether it is left out.
fn counted() -> bool {
    OWN.with_borrow_mut(|own| {
        own.as_mut().is_some_and(|own| match own.part.counted() {
            Counted::LeftOut => true,
            Counted::Drawn(step) => {
                own.take(step);
                false
            }
        })
    })
}

/// A draw of what moves comes.
fn single() {
    OWN.with_borrow_mut(|own| {
        if let Some(own) = own {
            let step = own.part.single();
            own.take(step);
        }
    });
}

/// Every draw of the stretch is in its list.
fn ends() {
    let Some(mut own) = OWN.take() else {
        return;
    };
    let step = own.part.ends();
    own.take(step);
    if step == Some(Step::Close)
        && let Ok(mut state) = STATE.lock()
        && let Some(picture) = state.pictures.get_mut(own.picture)
    {
        picture.list = Some(own.list.expose_provenance());
    }
}

/// Lists go to the card.
fn sent(lists: &[usize]) {
    if let Ok(mut state) = STATE.lock() {
        for picture in &mut state.pictures {
            if picture.list.is_some_and(|list| lists.contains(&list)) {
                picture.sent = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_fits_by_its_number_its_eyes_and_its_size() {
        let cases = [
            ((0, 1, 1024.0), Ok(1024)),
            ((3, 1, 2048.0), Ok(2048)),
            ((0, 1, 1.0), Ok(1)),
            ((4, 1, 1024.0), Err(Unfit::Pictures)),
            ((0, 2, 1024.0), Err(Unfit::Eyes(2))),
            ((0, 0, 1024.0), Err(Unfit::Eyes(0))),
            ((0, 1, 4096.0), Err(Unfit::Size(4096.0))),
            ((0, 1, 0.0), Err(Unfit::Size(0.0))),
            ((0, 1, 512.5), Err(Unfit::Size(512.5))),
        ];
        for ((picture, eyes, size), expected) in cases {
            assert_eq!(fits(picture, eyes, size), expected);
        }
        assert!(fits(0, 1, f32::NAN).is_err());
    }

    #[test]
    fn only_the_sun_s_passes_have_a_picture() {
        let cases = [
            (6, 0, Some(0)),
            (7, 3, Some(3)),
            (6, 4, None),
            (6, -1, None),
            (5, 0, None),
            (8, 0, None),
            (10, 1, None),
        ];
        for (kind, number, expected) in cases {
            assert_eq!(picture_of(kind, number), expected, "{kind} {number}");
        }
    }

    #[test]
    fn the_stub_puts_the_picture_above_the_eyes() {
        let code = stub(0x1234);
        // mov r10d,edi, shl r10,32, or rdx,r10
        assert_eq!(
            code[..10],
            [0x41, 0x89, 0xFA, 0x49, 0xC1, 0xE2, 0x20, 0x4C, 0x09, 0xD2]
        );
        assert_eq!(code[10..], code::jump(0x1234));
    }
}
