//! The draws of each pass on their way into a command list, at each known
//! build's own spots. Several of the game's threads record one pass at once,
//! each a stretch of its draws, so all that is kept here belongs to the
//! thread that records.
//!
//! Only draws whose number the card works out itself are told of. They are
//! what stands in many places, trees, grass and most props.
//!
//! One part of the mod may stand in for the game at such draws, and put lists
//! of its own among those the game hands the card for a frame. All else the
//! game tells its list while it records a stretch may go into one of those
//! too, so what is drawn there has the same settings and materials.

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use acevo_sys::game::{self, PassDraws, Thunk, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite};

/// Records a stretch of a pass's draws.
type Record = unsafe extern "system-unwind" fn(
    renderer: usize,
    pass: *const u32,
    view: usize,
    list: usize,
    rest: Rest,
    rest: usize,
    rest: usize,
    rest: usize,
    rest: usize,
    rest: usize,
    rest: usize,
    rest: usize,
);

/// What the recording is told behind its first four values. The mod hands
/// each on as it came.
type Rest = usize;

type DrawMany = unsafe extern "system-unwind" fn(
    list: usize,
    signature: usize,
    commands: usize,
    at: u64,
    most: u32,
);

type SetIndices = unsafe extern "system-unwind" fn(list: usize, view: *const Indices);

type SetVertices = unsafe extern "system-unwind" fn(list: usize, views: *const Views);

/// Anything else the recording tells its list, with no more than three values
/// behind it, all of them whole numbers or pointers.
type State = unsafe extern "system-unwind" fn(list: usize, a: usize, b: usize, c: usize) -> usize;

/// How many kinds of it there are, and the one that tells the list where to
/// draw, whose third value is the place of the depth's view.
const STATES: usize = 12;
const TARGETS: usize = 1;

/// Draws a model whose number the game knows itself, with Direct3D's five
/// numbers behind the list.
type DrawOne = unsafe extern "system-unwind" fn(
    list: usize,
    corners: Rest,
    things: Rest,
    first: Rest,
    base: Rest,
    first_thing: Rest,
);

/// Ends a list.
type Close = unsafe extern "system-unwind" fn(list: usize);

/// What it answers is not known to be nothing, so the mod hands it back.
type Submit = unsafe extern "system-unwind" fn(queue: usize, lists: *const Lists) -> usize;

/// The start and the end of pointers to the views of the vertices.
#[repr(C)]
struct Views {
    start: *const *const Vertices,
    end: *const *const Vertices,
}

/// The start and the end of pointers to the game's holders of lists.
#[repr(C)]
struct Lists {
    start: *const usize,
    end: *const usize,
}

/// What the game holds a list in, as far as it looks into it while it records
/// into one and on the way to the card.
#[repr(C)]
#[derive(Debug)]
pub(crate) struct Holder {
    /// The allocator, which only the opening of the list takes, and the mod
    /// opens its own by itself.
    allocator: usize,
    list: usize,
    /// Whether the list has a picture of shading rates, which the game writes
    /// and reads again.
    rated: AtomicU8,
}

const _: () = assert!(std::mem::offset_of!(Holder, list) == layout::LIST_DIRECT);
const _: () = assert!(std::mem::offset_of!(Holder, rated) == 0x10);

impl Holder {
    /// One of a list of Direct3D's.
    pub(crate) fn of(list: *mut c_void) -> Holder {
        Holder {
            allocator: 0,
            list: list.expose_provenance(),
            rated: AtomicU8::new(0),
        }
    }

    /// Its list is opened anew and has no picture of shading rates.
    pub(crate) fn opened(&self) {
        self.rated.store(0, Ordering::Relaxed);
    }

    /// Where it lies, for the game's own functions.
    pub(crate) fn address(&self) -> usize {
        (&raw const *self).expose_provenance()
    }
}

/// Where the indices of a model lie on the card, as Direct3D takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Indices {
    pub at: u64,
    pub bytes: u32,
    pub format: u32,
}

/// Where corners or things lie on the card, as Direct3D takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Vertices {
    pub at: u64,
    pub bytes: u32,
    pub stride: u32,
}

/// The pass a thread records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pass {
    /// The game's own number for what kind of pass it is.
    pub kind: u32,
    /// The part of the picture it draws into, left, top, right and bottom.
    pub picture: [i32; 4],
}

/// A draw whose number the card works out itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw {
    pub pass: Pass,
    pub indices: Indices,
    /// The corners of the model.
    pub model: Vertices,
    /// The things to draw it for.
    pub things: Vertices,
    /// How far into the buffer of commands its first one lies, in bytes.
    pub at: u64,
    /// How many commands there are at most.
    pub most: u32,
}

/// Who hears of each stretch and each draw, on the game's own threads, so it
/// answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub stretch: fn(&Pass),
    pub draw: fn(&Draw),
    /// The stretch is over and took this long, with all the mod did in it.
    pub recorded: fn(&Pass, Duration),
}

/// A stretch of a pass on its way into a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stretch {
    pub(crate) pass: Pass,
    /// Where the game has the pass.
    pub(crate) at: usize,
    pub(crate) renderer: usize,
    /// Direct3D's list.
    pub(crate) list: usize,
    /// Where the card's addresses of the pass's own values stand.
    pub(crate) values: usize,
    /// Whether the list is opened and closed for this stretch, so nothing
    /// else is recorded into it.
    pub(crate) opens: bool,
}

/// One of the draws as it is about to reach Direct3D, each a live object of
/// its for as long as the call lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Call {
    pub(crate) list: *mut c_void,
    pub(crate) signature: *mut c_void,
    pub(crate) commands: *mut c_void,
}

/// Who stands in for the game at some draws, on the game's own threads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StandIn {
    /// A thread starts a stretch. Answers where the holder of a list of its
    /// own lies, open and alive until the thread is done with the stretch,
    /// that is told all the game tells its list but the draws.
    pub(crate) enter: fn(&Stretch) -> Option<usize>,
    /// The thread is done with it.
    pub(crate) leave: fn(),
    /// Records something in a draw's place, or answers no and the game draws.
    pub(crate) draw: fn(&Draw, &Call) -> bool,
    /// These lists of Direct3D's go to the card. Answers the lists of its own
    /// in the order they go, each with the one of these it goes before.
    pub(crate) submit: fn(&[usize]) -> Vec<(usize, *mut c_void)>,
    /// They went, those lists among them, on this queue of Direct3D's.
    pub(crate) submitted: fn(*mut c_void),
}

/// Which piece of its pass a stretch is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    /// Whether it has the pass's first draw, and its last. The lists go to
    /// the card in the order of the pieces.
    pub(crate) first: bool,
    pub(crate) last: bool,
    /// Whether its list ends behind it.
    pub(crate) ends_list: bool,
    /// Which picture of the sun's shadows it draws, in a pass of theirs.
    pub(crate) shadow: i32,
}

/// Who sends the draws of a pass to different pictures, on the game's own
/// threads, each of these at once. All but the last are called within a
/// stretch, with its list open but for the start.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Parting {
    /// A thread starts a stretch.
    pub(crate) starts: fn(&Stretch, Piece),
    /// The game has told the list where to draw, with the place of the
    /// depth's view.
    pub(crate) targets: fn(usize),
    /// A draw comes whose number the card works out. Answers whether it is
    /// left out.
    pub(crate) counted: fn() -> bool,
    /// A draw comes whose number the game knows itself.
    pub(crate) single: fn(),
    /// Every draw of the stretch is recorded.
    pub(crate) ends: fn(),
    /// These lists of Direct3D's go to the card.
    pub(crate) sent: fn(&[usize]),
}

struct Installed {
    record: Record,
    draw: DrawMany,
    single: DrawOne,
    indices: SetIndices,
    vertices: SetVertices,
    states: [State; STATES],
    close: Close,
    submit: Submit,
    listener: OnceLock<Listener>,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether every jump goes to the mod.
static PATCHED: AtomicBool = AtomicBool::new(false);

static STAND_IN: OnceLock<StandIn> = OnceLock::new();

static PARTING: OnceLock<Parting> = OnceLock::new();

thread_local! {
    static PASS: Cell<Option<Pass>> = const { Cell::new(None) };
    static INDICES: Cell<Indices> = const { Cell::new(Indices { at: 0, bytes: 0, format: 0 }) };
    static VERTICES: Cell<[Vertices; 2]> =
        const { Cell::new([Vertices { at: 0, bytes: 0, stride: 0 }; 2]) };
    /// The game's holder of the list this thread records into, and the one
    /// that is told the same.
    static ECHO: Cell<Option<[usize; 2]>> = const { Cell::new(None) };
}

/// The holder that is told what the game tells this one, if there is one.
fn echo_of(list: usize) -> Option<usize> {
    let [game_s, own] = ECHO.get()?;
    (game_s == list).then_some(own)
}

/// Why nothing is heard of the draws.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} records its draws")]
    NotOnThisBuild(&'static str),
    #[error("the draws are already listened to")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then tells `listener` of each stretch of
/// a pass and each of its draws.
pub fn install(listener: Listener) -> Result<(), InstallError> {
    let installed = patched()?;
    if installed.listener.set(listener).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    Ok(())
}

/// Checks the build and every byte, then has `stand_in` record some draws in
/// the game's place.
pub(crate) fn stand_in(stand_in: StandIn) -> Result<(), InstallError> {
    patched()?;
    if STAND_IN.set(stand_in).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    Ok(())
}

/// Checks the build and every byte, then has `parting` send the draws of a
/// pass where they belong.
pub(crate) fn part(parting: Parting) -> Result<(), InstallError> {
    patched()?;
    if PARTING.set(parting).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    Ok(())
}

/// Who parts the draws, while this thread records a pass.
fn parting() -> Option<&'static Parting> {
    PASS.get().and_then(|_| PARTING.get())
}

/// The game's functions, taken over by the first who asks for them.
fn patched() -> Result<&'static Installed, InstallError> {
    if INSTALLED.get().is_none() {
        patch()?;
        PATCHED.store(true, Ordering::Release);
    }
    // where the patching failed half way the bytes are no longer the game's
    INSTALLED
        .get()
        .filter(|_| PATCHED.load(Ordering::Acquire))
        .ok_or(InstallError::AlreadyInstalled)
}

fn patch() -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let draws = build
        .pass_draws
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, draws)?;
    let address = |thunk: &Thunk| image.address(thunk.function).ok_or(PatchError::OutOfReach);
    let mut states = [on_state::<0> as State; STATES];
    for (state, thunk) in states.iter_mut().zip(&draws.states) {
        // SAFETY: the start of the game's function, whose bytes are checked above, and which takes the list and no more than three values behind it.
        *state = unsafe { std::mem::transmute::<usize, State>(address(thunk)?) };
    }
    let installed = Installed {
        // SAFETY: the start of the game's function, whose bytes are checked above, and whose three callers hand it these twelve values.
        record: unsafe { std::mem::transmute::<usize, Record>(address(&draws.record)?) },
        // SAFETY: the start of the game's function, whose bytes checked above take these five values.
        draw: unsafe { std::mem::transmute::<usize, DrawMany>(address(&draws.draw)?) },
        // SAFETY: as above, with the list and the five numbers of Direct3D's own.
        single: unsafe { std::mem::transmute::<usize, DrawOne>(address(&draws.single)?) },
        // SAFETY: as above, with the list alone.
        close: unsafe { std::mem::transmute::<usize, Close>(address(&draws.close)?) },
        // SAFETY: as above, with the list and the view alone.
        indices: unsafe { std::mem::transmute::<usize, SetIndices>(address(&draws.indices)?) },
        // SAFETY: as above, with the list and the pointers' start and end.
        vertices: unsafe { std::mem::transmute::<usize, SetVertices>(address(&draws.vertices)?) },
        states,
        // SAFETY: the start of the game's function, whose bytes checked above take the queue and the lists' start and end alone.
        submit: unsafe { std::mem::transmute::<usize, Submit>(address(&draws.submit)?) },
        listener: OnceLock::new(),
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (record, draw): (Record, DrawMany) = (on_record, on_draw);
    let (indices, vertices): (SetIndices, SetVertices) = (on_indices, on_vertices);
    let (single, close): (DrawOne, Close) = (on_single, on_close);
    let submit: Submit = on_submit;
    for (thunk, ours) in draws.states.iter().zip(ON_STATES) {
        take_over(image, thunk, ours as usize)?;
    }
    // the pass comes last, since the others do nothing outside of one
    for (thunk, ours) in [
        (&draws.submit, submit as usize),
        (&draws.indices, indices as usize),
        (&draws.vertices, vertices as usize),
        (&draws.single, single as usize),
        (&draws.close, close as usize),
        (&draws.draw, draw as usize),
        (&draws.record, record as usize),
    ] {
        take_over(image, thunk, ours)?;
    }
    Ok(())
}

fn check(image: Image, draws: &PassDraws) -> Result<(), PatchError> {
    let thunks = [
        &draws.record,
        &draws.draw,
        &draws.indices,
        &draws.vertices,
        &draws.submit,
        &draws.single,
        &draws.close,
    ];
    for thunk in thunks.into_iter().chain(&draws.states) {
        image.check(&[(thunk.at, &thunk.jump), (thunk.function, thunk.bytes)])?;
    }
    image.check(&draws.ninth)?;
    image.check(&draws.values)?;
    image.check(&[
        (draws.kind, &draws.kind_bytes),
        (draws.picture, &draws.picture_bytes),
        (draws.submitted, &draws.submitted_bytes),
        (draws.queue, &draws.queue_bytes),
        (draws.textures, &draws.textures_bytes),
        (draws.table, &draws.table_bytes),
        (draws.things, &draws.things_bytes),
        (draws.things_table, &draws.things_table_bytes),
        (draws.heap, &draws.heap_bytes),
        (draws.opens, &draws.opens_bytes),
        (draws.depth, &draws.depth_bytes),
        (draws.view, &draws.view_bytes),
        (draws.texture, &draws.texture_bytes),
        (draws.first, &draws.first_bytes),
        (draws.whole, &draws.whole_bytes),
        (draws.piece, &draws.piece_bytes),
        (draws.ends, &draws.ends_bytes),
    ])
}

/// Points the thunk's jump at `ours`.
pub(crate) fn take_over(image: Image, thunk: &Thunk, ours: usize) -> Result<(), PatchError> {
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    cave.fill(&code::jump(ours))?;
    let at = image.address(thunk.at).ok_or(PatchError::OutOfReach)?;
    // the thunk's jump differs from a call in its first byte alone
    let [_, d0, d1, d2, d3] = code::call(at, cave.address()).ok_or(PatchError::OutOfReach)?;
    let [jump, ..] = thunk.jump;
    overwrite(image, thunk.at, &thunk.jump, &[jump, d0, d1, d2, d3])
}

/// A thread records a stretch of a pass's draws.
unsafe extern "system-unwind" fn on_record(
    renderer: usize,
    pass: *const u32,
    view: usize,
    list: usize,
    a5: Rest,
    a6: Rest,
    a7: Rest,
    a8: Rest,
    a9: Rest,
    a10: Rest,
    a11: Rest,
    a12: Rest,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    let before = (PASS.get(), ECHO.get());
    // SAFETY: the pass is the game's, which its own function is about to read at the same places.
    let own = unsafe { read_pass(pass) };
    PASS.set(Some(own));
    let heard = installed.listener.get().map(|listener| {
        guard((), || (listener.stretch)(&own));
        (listener, Instant::now())
    });
    // the game looks at the lowest byte alone
    let opens = a11 & 0xFF != 0;
    let (stand_in, parting) = (STAND_IN.get(), PARTING.get());
    if stand_in.is_some() || parting.is_some() {
        let stretch = Stretch {
            pass: own,
            at: pass.expose_provenance(),
            renderer,
            // SAFETY: the list is the game's, which it is about to record into through the same pointer.
            list: unsafe { held(list, layout::LIST_DIRECT) },
            values: a9,
            opens,
        };
        let echo = stand_in.and_then(|stand_in| guard(None, || (stand_in.enter)(&stretch)));
        ECHO.set(echo.map(|own| [list, own]));
        if let Some(parting) = parting {
            // SAFETY: the pass is the game's, as above.
            let (shadow, ends_list) = unsafe { read_piece(pass) };
            let piece = Piece {
                // the game reads four bytes of the fifth value and one of the tenth
                first: a5.trailing_zeros() >= u32::BITS,
                last: a10 & 0xFF != 0,
                ends_list: opens || ends_list,
                shadow,
            };
            guard((), || (parting.starts)(&stretch, piece));
        }
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe {
        (installed.record)(
            renderer, pass, view, list, a5, a6, a7, a8, a9, a10, a11, a12,
        );
    };
    // where the recording ended its list by itself, the end was told before that
    if let Some(parting) = parting.filter(|_| !opens) {
        guard((), || (parting.ends)());
    }
    let (pass, echo) = before;
    ECHO.set(echo);
    if let Some(stand_in) = stand_in {
        guard((), || (stand_in.leave)());
    }
    if let Some((listener, start)) = heard {
        guard((), || (listener.recorded)(&own, start.elapsed()));
    }
    PASS.set(pass);
}

/// The mod's functions for all else a list is told, in the order the build
/// names the game's.
const ON_STATES: [State; STATES] = [
    on_state::<0>,
    on_state::<1>,
    on_state::<2>,
    on_state::<3>,
    on_state::<4>,
    on_state::<5>,
    on_state::<6>,
    on_state::<7>,
    on_state::<8>,
    on_state::<9>,
    on_state::<10>,
    on_state::<11>,
];

unsafe extern "system-unwind" fn on_state<const KIND: usize>(
    list: usize,
    a: usize,
    b: usize,
    c: usize,
) -> usize {
    let Some(state) = INSTALLED
        .get()
        .and_then(|installed| installed.states.get(KIND))
    else {
        return 0;
    };
    // SAFETY: the game's own function with the arguments the game passed.
    let answer = unsafe { state(list, a, b, c) };
    if let Some(own) = echo_of(list) {
        // SAFETY: as above, with a holder of the mod's own that is alive and whose list is open.
        unsafe { state(own, a, b, c) };
    }
    if KIND == TARGETS
        && let Some(parting) = parting()
    {
        guard((), || (parting.targets)(b));
    }
    answer
}

/// The game draws a model whose number it knows itself.
unsafe extern "system-unwind" fn on_single(
    list: usize,
    corners: Rest,
    things: Rest,
    first: Rest,
    base: Rest,
    first_thing: Rest,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    if let Some(parting) = parting() {
        guard((), || (parting.single)());
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.single)(list, corners, things, first, base, first_thing) };
}

/// The game ends a list.
unsafe extern "system-unwind" fn on_close(list: usize) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    if let Some(parting) = parting() {
        guard((), || (parting.ends)());
    }
    // SAFETY: the game's own function with the list the game passed.
    unsafe { (installed.close)(list) };
}

/// The pointer that stands `at` bytes into one of the game's objects.
///
/// # Safety
///
/// The object is live and has a pointer there.
unsafe fn held(object: usize, at: usize) -> usize {
    let place = ptr::with_exposed_provenance::<usize>(object.wrapping_add(at));
    // SAFETY: as the caller's contract says.
    unsafe { place.read() }
}

/// # Safety
///
/// `pass` is a pass of the game's.
unsafe fn read_pass(pass: *const u32) -> Pass {
    // SAFETY: the kind lies in the pass, as the caller's contract says.
    let kind = unsafe { pass.wrapping_byte_add(layout::PASS_KIND).read() };
    let picture = pass.wrapping_byte_add(layout::PASS_PICTURE);
    // SAFETY: as above, for the part of the picture.
    let picture = unsafe { picture.cast::<[i32; 4]>().read() };
    Pass { kind, picture }
}

/// Which picture of the sun's shadows a pass draws, where it is one of
/// theirs, and whether its list ends behind it.
///
/// # Safety
///
/// `pass` is a pass of the game's.
unsafe fn read_piece(pass: *const u32) -> (i32, bool) {
    let shadow = pass.wrapping_byte_add(layout::PASS_SHADOW).cast::<i32>();
    // SAFETY: the number lies in the pass, as the caller's contract says.
    let shadow = unsafe { shadow.read() };
    let ends = pass.wrapping_byte_add(layout::PASS_ENDS_LIST).cast::<u8>();
    // SAFETY: as above, for the byte.
    (shadow, unsafe { ends.read() } != 0)
}

unsafe extern "system-unwind" fn on_indices(list: usize, view: *const Indices) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    if PASS.get().is_some() && !view.is_null() {
        // SAFETY: the view is the game's, which Direct3D reads next.
        INDICES.set(unsafe { view.read() });
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.indices)(list, view) };
    if let Some(own) = echo_of(list) {
        // SAFETY: as above, with a holder of the mod's own that is alive and whose list is open.
        unsafe { (installed.indices)(own, view) };
    }
}

unsafe extern "system-unwind" fn on_vertices(list: usize, views: *const Views) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    if PASS.get().is_some() {
        // SAFETY: the pointers are the game's, which its own function reads next.
        VERTICES.set(unsafe { first_two(views) });
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.vertices)(list, views) };
    if let Some(own) = echo_of(list) {
        // SAFETY: as above, with a holder of the mod's own that is alive and whose list is open.
        unsafe { (installed.vertices)(own, views) };
    }
}

/// The first two views, with nothing for one that is not there.
///
/// # Safety
///
/// `views` holds the start and the end of pointers to views.
unsafe fn first_two(views: *const Views) -> [Vertices; 2] {
    // SAFETY: as the caller's contract says.
    let Views { start, end } = unsafe { views.read() };
    let count = end.addr().saturating_sub(start.addr()) / size_of::<*const Vertices>();
    [0, 1].map(|index| {
        if index >= count {
            return Vertices::default();
        }
        // SAFETY: the pointer lies before the end.
        let view = unsafe { start.wrapping_add(index).read() };
        // SAFETY: each pointer goes to a view, as the caller's contract says.
        unsafe { view.read_unaligned() }
    })
}

unsafe extern "system-unwind" fn on_draw(
    list: usize,
    signature: usize,
    commands: usize,
    at: u64,
    most: u32,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    if let Some(parting) = parting()
        && guard(false, || (parting.counted)())
    {
        return;
    }
    if let Some(pass) = PASS.get() {
        let [model, things] = VERTICES.get();
        let draw = Draw {
            pass,
            indices: INDICES.get(),
            model,
            things,
            at,
            most,
        };
        if let Some(listener) = installed.listener.get() {
            guard((), || (listener.draw)(&draw));
        }
        if let Some(stand_in) = STAND_IN.get() {
            let object = ptr::with_exposed_provenance_mut;
            let call = Call {
                // SAFETY: the list is the game's, which its own function reads at the same place next.
                list: object(unsafe { held(list, layout::LIST_DIRECT) }),
                // SAFETY: as above, for the holder of the signature, which starts with it.
                signature: object(unsafe { held(signature, 0) }),
                // SAFETY: as above, for the buffer of commands.
                commands: object(unsafe { held(commands, layout::BUFFER_DIRECT) }),
            };
            if guard(false, || (stand_in.draw)(&draw, &call)) {
                return;
            }
        }
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.draw)(list, signature, commands, at, most) };
}

/// Lists of the game's go to the card.
unsafe extern "system-unwind" fn on_submit(queue: usize, lists: *const Lists) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return 0;
    };
    if let Some(parting) = PARTING.get() {
        // SAFETY: the holders are the game's, which its own function reads at the same places next.
        let (_, direct) = unsafe { read_lists(lists) };
        guard((), || (parting.sent)(&direct));
    }
    let own = STAND_IN.get().and_then(|stand_in| {
        // SAFETY: the holders are the game's, which its own function reads at the same places next.
        let (holders, direct) = unsafe { read_lists(lists) };
        let own = guard(Vec::new(), || (stand_in.submit)(&direct));
        (!own.is_empty()).then_some((stand_in, holders, own))
    });
    let Some((stand_in, holders, own)) = own else {
        // SAFETY: the game's own function with the arguments the game passed.
        return unsafe { (installed.submit)(queue, lists) };
    };
    let own: Vec<(usize, Holder)> = own
        .into_iter()
        .map(|(before, list)| (before, Holder::of(list)))
        .collect();
    let holders = among(&holders, &own);
    let range = holders.as_ptr_range();
    let all = Lists {
        start: range.start,
        end: range.end,
    };
    // SAFETY: the game's own function with its queue and its lists, and more whose holders have the only thing it reads and outlive the call.
    let answer = unsafe { (installed.submit)(queue, &raw const all) };
    let [first, second] = layout::QUEUE_HOLDER;
    // SAFETY: the holder of the queue is the game's, which its own function read at the same places.
    let direct = [second, first].map(|at| unsafe { held(queue, at) });
    if let Some(&direct) = direct.iter().find(|&&direct| direct != 0) {
        let direct = ptr::with_exposed_provenance_mut(direct);
        guard((), || (stand_in.submitted)(direct));
    }
    answer
}

/// The game's holders with the mod's own among them, each before the one it
/// names, or behind all of them.
fn among(game_s: &[usize], own: &[(usize, Holder)]) -> Vec<usize> {
    let before = |place: usize| {
        let here = own.iter().filter(move |(at, _)| *at == place);
        here.map(|(_, holder)| holder.address())
    };
    let mut all: Vec<usize> = game_s
        .iter()
        .enumerate()
        .flat_map(|(place, &holder)| before(place).chain([holder]))
        .collect();
    let behind = own.iter().filter(|(at, _)| *at >= game_s.len());
    all.extend(behind.map(|(_, holder)| holder.address()));
    all
}

/// The game's holders of the lists, and the lists of Direct3D's in them.
///
/// # Safety
///
/// `lists` holds the start and the end of pointers to holders of lists.
unsafe fn read_lists(lists: *const Lists) -> (Vec<usize>, Vec<usize>) {
    // SAFETY: as the caller's contract says.
    let Lists { start, end } = unsafe { lists.read() };
    let count = end.addr().saturating_sub(start.addr()) / size_of::<usize>();
    (0..count)
        .map(|index| {
            // SAFETY: the pointer lies before the end.
            let holder = unsafe { start.wrapping_add(index).read() };
            // SAFETY: each pointer goes to a holder, as the caller's contract says.
            (holder, unsafe { held(holder, layout::LIST_DIRECT) })
        })
        .unzip()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;

    use super::*;

    #[derive(Debug, PartialEq)]
    enum Told {
        Stretch(Pass),
        Draw(Draw),
        /// A stretch is over, and whether it took as long as the game's part.
        Recorded(Pass, bool),
        GameRecords([usize; 11]),
        GameDraws(usize, usize, usize, u64, u32),
        GameSetsIndices(usize),
        GameSetsVertices(usize),
        /// Anything else, by its kind, with the list and its values.
        GameTells(usize, [usize; 4]),
        GameSubmits(usize, Vec<usize>),
        Enter(Stretch),
        Leave,
        /// The list, the signature and the buffer of commands of a draw.
        Offered([usize; 3]),
        Submit(Vec<usize>),
        Submitted(usize),
        /// Whoever parts the draws hears of a stretch, of its targets, of a
        /// draw of each way, of its end and of lists on their way.
        Starts(Stretch, Piece),
        Targets(usize),
        Counted,
        Single,
        Ends,
        Sent(Vec<usize>),
        /// The list and the five numbers of a draw.
        GameDrawsOne([usize; 6]),
        GameCloses(usize),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    fn tell(told: Told) {
        TOLD.lock().unwrap().push(told);
    }

    static INDICES_OF_IT: Indices = Indices {
        at: 0x1000,
        bytes: 96,
        format: 57,
    };
    static MODEL: Vertices = Vertices {
        at: 0x2000,
        bytes: 440,
        stride: 44,
    };
    static THINGS: Vertices = Vertices {
        at: 0x3000,
        bytes: 80,
        stride: 8,
    };

    /// Stands in for the game's recording, one draw with its buffers.
    unsafe extern "system-unwind" fn record(
        renderer: usize,
        _pass: *const u32,
        view: usize,
        list: usize,
        a5: Rest,
        a6: Rest,
        a7: Rest,
        a8: Rest,
        a9: Rest,
        a10: Rest,
        a11: Rest,
        a12: Rest,
    ) {
        tell(Told::GameRecords([
            renderer, view, list, a5, a6, a7, a8, a9, a10, a11, a12,
        ]));
        let start = Instant::now();
        while start.elapsed() < STRETCH {
            std::hint::spin_loop();
        }
        for (kind, state) in ON_STATES.iter().enumerate() {
            // SAFETY: the stand in looks at nothing.
            let answer = unsafe { state(list, 31, 32, 33) };
            assert_eq!(answer, kind + 100, "the game's own answer");
        }
        draw_one(list);
        if PARTED.load(Ordering::Relaxed) {
            // SAFETY: the stand in looks at nothing.
            unsafe { on_single(list, 41, 42, 43, 44, 45) };
            if a11 & 0xFF != 0 {
                // SAFETY: as above.
                unsafe { on_close(list) };
            }
        }
    }

    /// Whether a stretch has a draw of the other way too, and ends its list
    /// where it opened it.
    static PARTED: AtomicBool = AtomicBool::new(false);

    unsafe extern "system-unwind" fn single(
        list: usize,
        corners: Rest,
        things: Rest,
        first: Rest,
        base: Rest,
        first_thing: Rest,
    ) {
        tell(Told::GameDrawsOne([
            list,
            corners,
            things,
            first,
            base,
            first_thing,
        ]));
    }

    unsafe extern "system-unwind" fn close(list: usize) {
        tell(Told::GameCloses(list));
    }

    /// Whether whoever parts the draws leaves out the ones that are counted.
    static LEAVES_OUT: AtomicBool = AtomicBool::new(false);

    const PARTS: Parting = Parting {
        starts: |stretch, piece| tell(Told::Starts(*stretch, piece)),
        targets: |depth| tell(Told::Targets(depth)),
        counted: || {
            tell(Told::Counted);
            LEAVES_OUT.load(Ordering::Relaxed)
        },
        single: || tell(Told::Single),
        ends: || tell(Told::Ends),
        sent: |lists| tell(Told::Sent(lists.to_vec())),
    };

    unsafe extern "system-unwind" fn state<const KIND: usize>(
        list: usize,
        a: usize,
        b: usize,
        c: usize,
    ) -> usize {
        tell(Told::GameTells(KIND, [list, a, b, c]));
        // the echo's answer is nobody's
        if list == ECHO_OF_IT.load(Ordering::Relaxed) {
            999
        } else {
            KIND + 100
        }
    }

    const STATES_OF_IT: [State; STATES] = [
        state::<0>,
        state::<1>,
        state::<2>,
        state::<3>,
        state::<4>,
        state::<5>,
        state::<6>,
        state::<7>,
        state::<8>,
        state::<9>,
        state::<10>,
        state::<11>,
    ];

    /// What a stretch tells these lists, each of them in turn, up to its draw.
    fn told_to(lists: &[usize]) -> Vec<Told> {
        let states = (0..STATES).flat_map(|kind| {
            let each = lists.iter();
            each.map(move |&list| Told::GameTells(kind, [list, 31, 32, 33]))
        });
        let vertices = lists.iter().copied().map(Told::GameSetsVertices);
        let indices = lists.iter().copied().map(Told::GameSetsIndices);
        states.chain(vertices).chain(indices).collect()
    }

    /// The holder that is told the same as the game's, nought for none.
    static ECHO_OF_IT: AtomicUsize = AtomicUsize::new(0);

    /// How long the game's part of a stretch takes at least.
    const STRETCH: Duration = Duration::from_millis(2);

    /// Where a draw says its signature and its commands are held.
    static HELD: Mutex<[usize; 2]> = Mutex::new([21, 22]);

    fn draw_one(list: usize) {
        let [signature, commands] = *HELD.lock().unwrap();
        let both = [&raw const MODEL, &raw const THINGS];
        let range = both.as_ptr_range();
        let views = Views {
            start: range.start,
            end: range.end,
        };
        // SAFETY: the stand in looks at nothing, and the mod at the values above.
        unsafe { on_vertices(list, &raw const views) };
        // SAFETY: as above.
        unsafe { on_indices(list, &raw const INDICES_OF_IT) };
        // SAFETY: neither looks at more than the numbers while nobody stands in, and then the test names holders.
        unsafe { on_draw(list, signature, commands, 64, 3) };
    }

    unsafe extern "system-unwind" fn draw(
        list: usize,
        signature: usize,
        commands: usize,
        at: u64,
        most: u32,
    ) {
        tell(Told::GameDraws(list, signature, commands, at, most));
    }

    unsafe extern "system-unwind" fn indices(list: usize, _view: *const Indices) {
        tell(Told::GameSetsIndices(list));
    }

    unsafe extern "system-unwind" fn vertices(list: usize, _views: *const Views) {
        tell(Told::GameSetsVertices(list));
    }

    unsafe extern "system-unwind" fn submit(queue: usize, lists: *const Lists) -> usize {
        // SAFETY: the test names holders of lists.
        let (_, direct) = unsafe { read_lists(lists) };
        tell(Told::GameSubmits(queue, direct));
        77
    }

    /// Whether the one who stands in takes what it is offered.
    static TAKES: AtomicBool = AtomicBool::new(true);

    const STANDS_IN: StandIn = StandIn {
        enter: |stretch| {
            tell(Told::Enter(*stretch));
            Some(ECHO_OF_IT.load(Ordering::Relaxed)).filter(|&echo| echo != 0)
        },
        leave: || tell(Told::Leave),
        draw: |_, call| {
            let objects = [call.list, call.signature, call.commands];
            tell(Told::Offered(objects.map(<*mut c_void>::addr)));
            TAKES.load(Ordering::Relaxed)
        },
        submit: |lists| {
            tell(Told::Submit(lists.to_vec()));
            if !TAKES.load(Ordering::Relaxed) {
                return Vec::new();
            }
            [(0, 0x97), (1, 0x98), (1, 0x99), (2, 0x9A)]
                .map(|(before, list)| (before, ptr::without_provenance_mut(list)))
                .to_vec()
        },
        submitted: |queue| tell(Told::Submitted(queue.addr())),
    };

    fn expose<T>(object: &T) -> usize {
        (&raw const *object).expose_provenance()
    }

    /// Runs `work` and answers what was told meanwhile.
    fn told_by(work: impl FnOnce()) -> Vec<Told> {
        TOLD.lock().unwrap().clear();
        work();
        std::mem::take(&mut *TOLD.lock().unwrap())
    }

    /// The game's functions are taken over once a process, so this runs at the
    /// end of the test that does it.
    fn who_stands_in_draws_and_submits_in_the_game_s_place(raw: *const u32, pass: Pass) {
        let held_by = |list| Holder::of(ptr::without_provenance_mut(list));
        let (list, echo) = (held_by(0x71), held_by(0x75));
        let (signature, commands) = ([0x72_usize], [1, 2, 0x73_usize]);
        let (held_list, held) = (list.address(), [expose(&signature), expose(&commands)]);
        *HELD.lock().unwrap() = held;
        assert!(STAND_IN.set(STANDS_IN).is_ok());
        let record_with = |eleventh| {
            // SAFETY: the pass and the holders above have all that is looked at.
            unsafe { on_record(1, raw, 3, held_list, 5, 6, 7, 8, 9, 10, eleventh, 12) };
        };
        let record = || record_with(11);
        let offered = |eleventh: usize, lists: &[usize]| {
            let mut told = vec![
                Told::Stretch(pass),
                Told::Enter(Stretch {
                    pass,
                    at: raw.addr(),
                    renderer: 1,
                    list: 0x71,
                    values: 9,
                    opens: eleventh == 11,
                }),
                Told::GameRecords([1, 3, held_list, 5, 6, 7, 8, 9, 10, eleventh, 12]),
            ];
            told.extend(told_to(lists));
            told.extend([
                Told::Draw(Draw {
                    pass,
                    indices: INDICES_OF_IT,
                    model: MODEL,
                    things: THINGS,
                    at: 64,
                    most: 3,
                }),
                Told::Offered([0x71, 0x72, 0x73]),
            ]);
            told
        };
        // the eleventh value is a single byte, and the rest of it means nothing
        for eleventh in [11, 0x100] {
            let mut taken = offered(eleventh, &[held_list]);
            taken.extend([Told::Leave, Told::Recorded(pass, true)]);
            assert_eq!(told_by(|| record_with(eleventh)), taken);
        }

        // what the game tells its list a second one hears too, all but the draw
        ECHO_OF_IT.store(echo.address(), Ordering::Relaxed);
        let mut both = offered(11, &[held_list, echo.address()]);
        both.extend([Told::Leave, Told::Recorded(pass, true)]);
        assert_eq!(told_by(record), both);
        ECHO_OF_IT.store(0, Ordering::Relaxed);
        // and once the stretch is over it hears nothing
        let after = [
            Told::GameSetsVertices(held_list),
            Told::GameSetsIndices(held_list),
            Told::GameDraws(held_list, held[0], held[1], 64, 3),
        ];
        assert_eq!(told_by(|| draw_one(held_list)), after);

        let other = held_by(0x74);
        let holders = [held_list, other.address()];
        let range = holders.as_ptr_range();
        let lists = Lists {
            start: range.start,
            end: range.end,
        };
        let submit = |queue: &[usize; 2]| {
            // SAFETY: the queue's holder and the lists' have all that is looked at.
            assert_eq!(unsafe { on_submit(expose(queue), &raw const lists) }, 77);
        };
        // the holder's second pointer is the queue, or the first where it is null
        for (queue, direct) in [([0x81, 0x82], 0x82), ([0x81, 0], 0x81)] {
            let expected = [
                Told::Submit(vec![0x71, 0x74]),
                Told::GameSubmits(expose(&queue), vec![0x97, 0x71, 0x98, 0x99, 0x74, 0x9A]),
                Told::Submitted(direct),
            ];
            assert_eq!(told_by(|| submit(&queue)), expected);
        }

        // what it does not take stays the game's
        TAKES.store(false, Ordering::Relaxed);
        let mut left = offered(11, &[held_list]);
        let [signature, commands] = held;
        left.push(Told::GameDraws(held_list, signature, commands, 64, 3));
        left.extend([Told::Leave, Told::Recorded(pass, true)]);
        assert_eq!(told_by(record), left);
        let queue = [0x81, 0x82];
        let expected = [
            Told::Submit(vec![0x71, 0x74]),
            Told::GameSubmits(expose(&queue), vec![0x71, 0x74]),
        ];
        assert_eq!(told_by(|| submit(&queue)), expected);
    }

    /// What was told of the parting alone, and of what it is about.
    fn of_the_parting(told: Vec<Told>) -> Vec<Told> {
        let about = |told: &Told| {
            matches!(
                told,
                Told::Starts(..)
                    | Told::Targets(_)
                    | Told::Counted
                    | Told::Single
                    | Told::Ends
                    | Told::Sent(_)
                    | Told::GameDraws(..)
                    | Told::GameDrawsOne(_)
                    | Told::GameCloses(_)
                    | Told::Leave
            )
        };
        told.into_iter().filter(about).collect()
    }

    /// Runs last of all, with the one above still standing in and taking
    /// nothing.
    fn who_parts_a_pass_hears_of_each_draw_by_its_way(raw: &mut [u32], pass: Pass) {
        PARTED.store(true, Ordering::Relaxed);
        assert!(PARTING.set(PARTS).is_ok());
        let list = Holder::of(ptr::without_provenance_mut(0x71));
        let held_list = list.address();
        let [signature, commands] = *HELD.lock().unwrap();
        // the first draw, whether the stretch is the last and whether it opens its list, then the bytes of the pass that say which picture it draws and whether its list ends, and what is told
        let cases = [
            ([0, 1, 1], [2, 0], [true, true, true], 2),
            ([256, 0, 1], [0, 0], [false, false, true], 0),
            ([0, 0x101, 0], [3, 1], [true, true, true], 3),
            ([1 << 32, 0x100, 0], [-1, 0], [true, false, false], -1),
        ];
        for ([from, last, opens], [shadow, ends], expected, number) in cases {
            raw[layout::PASS_SHADOW / 4] = i32::cast_unsigned(shadow);
            raw[layout::PASS_ENDS_LIST / 4] = i32::cast_unsigned(ends);
            let [first, is_last, ends_list] = expected;
            for leaves_out in [false, true] {
                LEAVES_OUT.store(leaves_out, Ordering::Relaxed);
                let told = told_by(|| {
                    // SAFETY: the pass and the list's holder have all that is looked at.
                    unsafe {
                        on_record(
                            1,
                            raw.as_ptr(),
                            3,
                            held_list,
                            from,
                            6,
                            7,
                            8,
                            9,
                            last,
                            opens,
                            12,
                        );
                    };
                });
                let stretch = Stretch {
                    pass,
                    at: raw.as_ptr().addr(),
                    renderer: 1,
                    list: 0x71,
                    values: 9,
                    opens: opens == 1,
                };
                let piece = Piece {
                    first,
                    last: is_last,
                    ends_list,
                    shadow: number,
                };
                let mut expected = vec![
                    Told::Starts(stretch, piece),
                    Told::Targets(32),
                    Told::Counted,
                ];
                if !leaves_out {
                    expected.push(Told::GameDraws(held_list, signature, commands, 64, 3));
                }
                expected.push(Told::Single);
                expected.push(Told::GameDrawsOne([held_list, 41, 42, 43, 44, 45]));
                // the end is told while the list is still open
                expected.push(Told::Ends);
                if opens == 1 {
                    expected.push(Told::GameCloses(held_list));
                }
                expected.push(Told::Leave);
                assert_eq!(of_the_parting(told), expected);
            }
        }

        // outside of a pass only the lists that go are told
        let outside = told_by(|| {
            draw_one(held_list);
            // SAFETY: the stand in looks at nothing.
            unsafe { on_single(held_list, 1, 2, 3, 4, 5) };
            // SAFETY: as above.
            unsafe { on_close(held_list) };
            let holders = [held_list];
            let range = holders.as_ptr_range();
            let lists = Lists {
                start: range.start,
                end: range.end,
            };
            let queue = [0x81_usize, 0x82];
            // SAFETY: the queue's holder and the list's have all that is looked at.
            unsafe { on_submit(expose(&queue), &raw const lists) };
        });
        let expected = [
            Told::GameDraws(held_list, signature, commands, 64, 3),
            Told::GameDrawsOne([held_list, 1, 2, 3, 4, 5]),
            Told::GameCloses(held_list),
            Told::Sent(vec![0x71]),
        ];
        assert_eq!(of_the_parting(outside), expected);
    }

    #[test]
    fn a_draw_is_told_with_its_pass_and_buffers_and_the_game_s_calls_go_on() {
        let listener = Listener {
            stretch: |pass| tell(Told::Stretch(*pass)),
            draw: |draw| tell(Told::Draw(*draw)),
            recorded: |pass, took| tell(Told::Recorded(*pass, took >= STRETCH)),
        };
        let installed = Installed {
            record,
            draw,
            single,
            indices,
            vertices,
            states: STATES_OF_IT,
            close,
            submit,
            listener: OnceLock::from(listener),
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(
            install(listener),
            Err(InstallError::AlreadyInstalled)
        ));
        let game_s = || {
            [
                Told::GameSetsVertices(4),
                Told::GameSetsIndices(4),
                Told::GameDraws(4, 21, 22, 64, 3),
            ]
        };

        // outside of a pass the game's calls go on and nobody hears of them
        draw_one(4);
        assert_eq!(*TOLD.lock().unwrap(), game_s());
        TOLD.lock().unwrap().clear();

        let mut pass = [0_u32; layout::PASS_ENDS_LIST / 4 + 1];
        pass[0] = 7;
        pass[layout::PASS_PICTURE / 4..][..4].copy_from_slice(&[1, 2, 1920, 1080]);
        // SAFETY: the pass above has all the mod reads, and the stand in looks at none of it.
        unsafe { on_record(1, pass.as_ptr(), 3, 4, 5, 6, 7, 8, 9, 10, 11, 12) };
        let mut raw = pass;
        let pass = Pass {
            kind: 7,
            picture: [1, 2, 1920, 1080],
        };
        let [_, _, draws] = game_s();
        let told = Draw {
            pass,
            indices: INDICES_OF_IT,
            model: MODEL,
            things: THINGS,
            at: 64,
            most: 3,
        };
        let mut expected = vec![
            Told::Stretch(pass),
            Told::GameRecords([1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]),
        ];
        expected.extend(told_to(&[4]));
        expected.extend([Told::Draw(told), draws, Told::Recorded(pass, true)]);
        assert_eq!(*TOLD.lock().unwrap(), expected);
        TOLD.lock().unwrap().clear();

        // the pass is over once its recording is
        draw_one(4);
        assert_eq!(*TOLD.lock().unwrap(), game_s());

        who_stands_in_draws_and_submits_in_the_game_s_place(raw.as_ptr(), pass);
        who_parts_a_pass_hears_of_each_draw_by_its_way(&mut raw, pass);
    }

    #[test]
    fn a_draw_with_one_buffer_of_corners_has_no_things() {
        let one = [&raw const MODEL];
        let range = one.as_ptr_range();
        let views = Views {
            start: range.start,
            end: range.end,
        };
        // SAFETY: the pointer above goes to a view.
        let read = unsafe { first_two(&raw const views) };
        assert_eq!(read, [MODEL, Vertices::default()]);
    }
}
