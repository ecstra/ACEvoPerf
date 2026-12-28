//! The draws of each pass on their way into a command list, at each known
//! build's own spots. Several of the game's threads record one pass at once,
//! each a stretch of its draws, so all that is kept here belongs to the
//! thread that records.
//!
//! Listeners are told of the draws whose number the card works out itself.
//! They are what stands in many places, trees, grass and most props. What
//! stands once, houses above all, the game draws by numbers of its own, and
//! only the one who stands in hears of that.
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
use crate::model_lists;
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

type DrawOne = unsafe extern "system-unwind" fn(
    list: usize,
    corners: u32,
    times: u32,
    first: u32,
    base: i32,
    first_time: u32,
);

type SetIndices = unsafe extern "system-unwind" fn(list: usize, view: *const Indices);

type SetVertices = unsafe extern "system-unwind" fn(list: usize, views: *const Views);

/// Anything else the recording tells its list, with no more than three values
/// behind it, all of them whole numbers or pointers.
type State = unsafe extern "system-unwind" fn(list: usize, a: usize, b: usize, c: usize) -> usize;

/// How many kinds of it there are, and which of them sets a buffer of values,
/// which a table and which the pipeline.
const STATES: usize = 12;
const VALUES: usize = 5;
const TABLE: usize = 6;
const PIPELINE: usize = 7;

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
    /// Whether its pixels take their samples by the number of the triangle in
    /// the draw, as the game has the leaves of its depth passes do.
    pub by_number: bool,
    /// Where one of the game's programs bends it in the wind, the card's
    /// address of the table with its material's own values.
    pub wind: Option<u64>,
}

/// What Direct3D is told with a draw of the game's own numbers, as it takes
/// them from a buffer too.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub corners: u32,
    pub times: u32,
    /// The first number of the list, and what is added to each.
    pub first: u32,
    pub base: i32,
    pub first_time: u32,
}

/// A draw of a thing that stands once, whose program does nothing to its
/// corners but put them where the thing stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct One {
    pub pass: Pass,
    pub indices: Indices,
    /// The corners of the model.
    pub model: Vertices,
    pub asked: Asked,
    /// The card's address of the thing's own values, which start with where
    /// it stands from the camera, three rows of a matrix.
    pub values: u64,
    /// As for a draw of many.
    pub by_number: bool,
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
    /// The number of the view it draws, an eye's or a screen's, and whether
    /// it draws the next one too, each in a half of its part of the picture.
    pub(crate) view: u32,
    pub(crate) both_eyes: bool,
}

/// One of the draws as it is about to reach Direct3D, each a live object of
/// its for as long as the call lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Call {
    pub(crate) list: *mut c_void,
    pub(crate) signature: *mut c_void,
    pub(crate) commands: *mut c_void,
    /// Whether it draws each thing twice, once for each eye.
    pub(crate) each_eye: bool,
}

/// The same for a draw of a thing that stands once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OneCall {
    pub(crate) list: *mut c_void,
    pub(crate) each_eye: bool,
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
    /// The same for a thing that stands once.
    pub(crate) one: fn(&One, &OneCall) -> bool,
    /// These lists of Direct3D's go to the card. Answers the lists of its own
    /// in the order they go, each with the one of these it goes before.
    pub(crate) submit: fn(&[usize]) -> Vec<(usize, *mut c_void)>,
    /// They went, those lists among them, on this queue of Direct3D's.
    pub(crate) submitted: fn(*mut c_void),
}

struct Installed {
    record: Record,
    draw: DrawMany,
    one: DrawOne,
    indices: SetIndices,
    vertices: SetVertices,
    states: [State; STATES],
    submit: Submit,
    listener: OnceLock<Listener>,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Whether every jump goes to the mod.
static PATCHED: AtomicBool = AtomicBool::new(false);

static STAND_IN: OnceLock<StandIn> = OnceLock::new();

thread_local! {
    static PASS: Cell<Option<Pass>> = const { Cell::new(None) };
    static INDICES: Cell<Indices> = const { Cell::new(Indices { at: 0, bytes: 0, format: 0 }) };
    static VERTICES: Cell<[Vertices; 2]> =
        const { Cell::new([Vertices { at: 0, bytes: 0, stride: 0 }; 2]) };
    /// The game's holder of the list this thread records into, and the one
    /// that is told the same.
    static ECHO: Cell<Option<[usize; 2]>> = const { Cell::new(None) };
    /// Whether the pass draws both eyes at once, and whether the pipeline
    /// that is set does so. The game has no such one for some materials.
    static BOTH_EYES: Cell<bool> = const { Cell::new(false) };
    static EACH_EYE: Cell<bool> = const { Cell::new(false) };
    /// Whether that pipeline spreads the samples of a leaf by the number of
    /// the triangle.
    static BY_NUMBER: Cell<bool> = const { Cell::new(false) };
    /// Whether that pipeline bends what it draws in the wind.
    static BENDS: Cell<bool> = const { Cell::new(false) };
    /// Whether that pipeline places a corner by its tangent or its number.
    static BY_TANGENT: Cell<bool> = const { Cell::new(false) };
    /// The number the table with a material's values has in the root
    /// signature, and the one of the material that is set, nought for none.
    static MATERIAL_NUMBER: Cell<u32> = const { Cell::new(0) };
    static MATERIAL: Cell<u64> = const { Cell::new(0) };
    /// Whether that pipeline only puts a corner where its thing stands.
    static PLAIN: Cell<bool> = const { Cell::new(false) };
    /// The number a thing's own values have there, and the card's address of
    /// the ones that are set, nought for none.
    static OWN_NUMBER: Cell<u32> = const { Cell::new(0) };
    static OWN_VALUES: Cell<u64> = const { Cell::new(0) };
}

/// Whether a pipeline of this key takes a shader that does.
fn is_by_number(key: u64) -> bool {
    let pass = key >> layout::KEY_PASS_FROM & layout::KEY_PASS;
    key & layout::KEY_CUT == layout::KEY_CUT_BY_SAMPLES && layout::PASSES_BY_NUMBER.contains(&pass)
}

/// The number of the program for the corners one of this key takes, where it
/// is one of the game's table.
fn program(key: u64) -> Option<u64> {
    let program = key >> layout::KEY_PROGRAM_FROM & layout::KEY_PROGRAM;
    (kind_of_program(key) == layout::KEY_CORNERS_BY_PROGRAM).then_some(program)
}

fn kind_of_program(key: u64) -> u64 {
    key >> layout::KEY_CORNERS_FROM & layout::KEY_CORNERS
}

/// Whether the corners of one of this key go through the game's plain
/// program, which knows no bones, no list of things and no wind.
fn is_plain(key: u64) -> bool {
    let kind = kind_of_program(key);
    kind != layout::KEY_CORNERS_BY_PROGRAM && !layout::KEY_CORNERS_WITH_MORE.contains(&kind)
}

/// Whether that program knows the wind.
fn bends(key: u64) -> bool {
    program(key).is_some_and(|program| layout::PROGRAMS_IN_THE_WIND.contains(&program))
}

/// The second list of the corners of what this thread is about to draw, where
/// there is one and the draw only writes depth.
fn second_list() -> Option<Indices> {
    let depth = PASS
        .get()
        .is_some_and(|pass| layout::PASSES_OF_DEPTH.contains(&pass.kind));
    if !depth || BY_TANGENT.get() {
        return None;
    }
    model_lists::second(INDICES.get())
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

/// Checks the build and every byte, then has the draws that only write depth
/// go by the second list of a model's corners, where it has one.
pub(crate) fn listen() -> Result<(), InstallError> {
    patched().map(|_| ())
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
        // SAFETY: as above. It jumps on to Direct3D's own with all it is handed, the list and these five values.
        one: unsafe { std::mem::transmute::<usize, DrawOne>(address(&draws.one)?) },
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
    let (record, draw, one): (Record, DrawMany, DrawOne) = (on_record, on_draw, on_one);
    let (indices, vertices): (SetIndices, SetVertices) = (on_indices, on_vertices);
    let submit: Submit = on_submit;
    for (thunk, ours) in draws.states.iter().zip(ON_STATES) {
        take_over(image, thunk, ours as usize)?;
    }
    // the pass comes last, since the others do nothing outside of one
    for (thunk, ours) in [
        (&draws.submit, submit as usize),
        (&draws.indices, indices as usize),
        (&draws.vertices, vertices as usize),
        (&draws.draw, draw as usize),
        (&draws.one, one as usize),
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
        &draws.one,
        &draws.indices,
        &draws.vertices,
        &draws.submit,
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
        (draws.table, &draws.table_bytes),
        (draws.things, &draws.things_bytes),
        (draws.things_table, &draws.things_table_bytes),
        (draws.heap, &draws.heap_bytes),
        (draws.opens, &draws.opens_bytes),
        (draws.depth, &draws.depth_bytes),
        (draws.view, &draws.view_bytes),
        (draws.texture, &draws.texture_bytes),
        (draws.start, &draws.start_bytes),
        (draws.number, &draws.number_bytes),
        (draws.both_eyes, &draws.both_eyes_bytes),
        (draws.key, &draws.key_bytes),
        (draws.keyed, &draws.keyed_bytes),
        (draws.each_eye, &draws.each_eye_bytes),
        (draws.cut, &draws.cut_bytes),
        (draws.pass_of, &draws.pass_of_bytes),
        (draws.numbered, &draws.numbered_bytes),
        (draws.corners, &draws.corners_bytes),
        (draws.program, &draws.program_bytes),
        (draws.material, &draws.material_bytes),
        (draws.own_values, &draws.own_values_bytes),
        (draws.plain, &draws.plain_bytes),
    ])?;
    for (kind, bytes) in &draws.kinds {
        image.check(&[(*kind, bytes)])?;
    }
    Ok(())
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
    let before = (PASS.get(), ECHO.get(), BOTH_EYES.get());
    // SAFETY: the pass is the game's, which its own function is about to read at the same places.
    let own = unsafe { read_pass(pass) };
    // SAFETY: as above.
    let (number, both_eyes) = unsafe { read_view(pass) };
    let number_at = |at| ptr::with_exposed_provenance::<u32>(renderer.wrapping_add(at));
    // SAFETY: the renderer is the game's, whose recording is about to read the number at the same place.
    MATERIAL_NUMBER.set(unsafe { number_at(layout::RENDERER_MATERIAL).read() });
    // SAFETY: as above.
    OWN_NUMBER.set(unsafe { number_at(layout::RENDERER_OWN_VALUES).read() });
    MATERIAL.set(0);
    OWN_VALUES.set(0);
    PASS.set(Some(own));
    BOTH_EYES.set(both_eyes);
    EACH_EYE.set(false);
    BY_NUMBER.set(false);
    BENDS.set(false);
    BY_TANGENT.set(false);
    PLAIN.set(false);
    let heard = installed.listener.get().map(|listener| {
        guard((), || (listener.stretch)(&own));
        (listener, Instant::now())
    });
    let stand_in = STAND_IN.get();
    if let Some(stand_in) = stand_in {
        let stretch = Stretch {
            pass: own,
            at: pass.expose_provenance(),
            renderer,
            // SAFETY: the list is the game's, which it is about to record into through the same pointer.
            list: unsafe { held(list, layout::LIST_DIRECT) },
            values: a9,
            // the game looks at the lowest byte alone
            opens: a11 & 0xFF != 0,
            view: number,
            both_eyes,
        };
        let echo = guard(None, || (stand_in.enter)(&stretch));
        ECHO.set(echo.map(|own| [list, own]));
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe {
        (installed.record)(
            renderer, pass, view, list, a5, a6, a7, a8, a9, a10, a11, a12,
        );
    };
    let (pass, echo, both_eyes) = before;
    ECHO.set(echo);
    BOTH_EYES.set(both_eyes);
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
    if KIND == PIPELINE && PASS.get().is_some() {
        let key = a.wrapping_sub(layout::PIPELINE_KEY_BEFORE);
        // SAFETY: a draw's pipeline lies in a table behind its key. The few others a recording sets lie in a row of the game's, never first, so what stands before them is there too.
        let key = unsafe { held(key, 0) } as u64;
        EACH_EYE.set(BOTH_EYES.get() && key & layout::KEY_EACH_EYE != 0);
        BY_NUMBER.set(is_by_number(key));
        BENDS.set(bends(key));
        BY_TANGENT.set(program(key) == Some(layout::PROGRAM_BY_TANGENT));
        PLAIN.set(is_plain(key));
    }
    // the game hands the number on in the lower half alone
    let number = a & 0xFFFF_FFFF;
    if KIND == TABLE && PASS.get().is_some() && number == MATERIAL_NUMBER.get() as usize {
        MATERIAL.set(b as u64);
    }
    if KIND == VALUES && PASS.get().is_some() && number == OWN_NUMBER.get() as usize {
        OWN_VALUES.set(b as u64);
    }
    // SAFETY: the game's own function with the arguments the game passed.
    let answer = unsafe { state(list, a, b, c) };
    if let Some(own) = echo_of(list) {
        // SAFETY: as above, with a holder of the mod's own that is alive and whose list is open.
        unsafe { state(own, a, b, c) };
    }
    answer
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

/// The number of the view the pass draws, and whether it draws both eyes.
///
/// # Safety
///
/// `pass` is a pass of the game's.
unsafe fn read_view(pass: *const u32) -> (u32, bool) {
    // SAFETY: the number lies in the pass, as the caller's contract says.
    let view = unsafe { pass.wrapping_byte_add(layout::PASS_VIEW).read() };
    let both_eyes = pass.cast::<u8>().wrapping_add(layout::PASS_BOTH_EYES);
    // SAFETY: as above, for the byte.
    (view, unsafe { both_eyes.read() } != 0)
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
    if let Some(pass) = PASS.get() {
        let [model, things] = VERTICES.get();
        let draw = Draw {
            pass,
            indices: INDICES.get(),
            model,
            things,
            at,
            most,
            by_number: BY_NUMBER.get(),
            wind: Some(MATERIAL.get()).filter(|&at| at != 0 && BENDS.get()),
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
                each_eye: EACH_EYE.get(),
            };
            if guard(false, || (stand_in.draw)(&draw, &call)) {
                return;
            }
        }
    }
    let second = second_list();
    if let Some(second) = &second {
        // SAFETY: the game's own function with its own list and a view that lives for the call.
        unsafe { (installed.indices)(list, second) };
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.draw)(list, signature, commands, at, most) };
    if second.is_some() {
        // the game may draw more by the list it set
        // SAFETY: as above.
        unsafe { (installed.indices)(list, &INDICES.get()) };
    }
}

/// The draw of a thing that stands once, where the one who stands in may take
/// it. One with a second stream of corners has bones or stands in many places.
fn one_of(asked: Asked) -> Option<One> {
    let pass = PASS.get()?;
    let [model, more] = VERTICES.get();
    let values = OWN_VALUES.get();
    (PLAIN.get() && more.at == 0 && values != 0).then(|| One {
        pass,
        indices: INDICES.get(),
        model,
        asked,
        values,
        by_number: BY_NUMBER.get(),
    })
}

unsafe extern "system-unwind" fn on_one(
    list: usize,
    corners: u32,
    times: u32,
    first: u32,
    base: i32,
    first_time: u32,
) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    let asked = Asked {
        corners,
        times,
        first,
        base,
        first_time,
    };
    if let (Some(one), Some(stand_in)) = (one_of(asked), STAND_IN.get()) {
        let call = OneCall {
            // SAFETY: the list is the game's, which its own function reads at the same place next.
            list: ptr::with_exposed_provenance_mut(unsafe { held(list, layout::LIST_DIRECT) }),
            each_eye: EACH_EYE.get(),
        };
        if guard(false, || (stand_in.one)(&one, &call)) {
            return;
        }
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.one)(list, corners, times, first, base, first_time) };
}

/// Lists of the game's go to the card.
unsafe extern "system-unwind" fn on_submit(queue: usize, lists: *const Lists) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return 0;
    };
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
        /// All it is handed but for what is added to each number, and that.
        GameDrawsOne(usize, [u32; 4], i32),
        GameSetsIndices(usize),
        /// Another view of the indices than the one the game has.
        ModSetsIndices(usize, Indices),
        GameSetsVertices(usize),
        /// Anything else, by its kind, with the list and its values.
        GameTells(usize, [usize; 4]),
        GameSubmits(usize, Vec<usize>),
        Enter(Stretch),
        Leave,
        /// The list, the signature and the buffer of commands of a draw, and
        /// whether it draws each thing for each eye.
        Offered([usize; 3], bool),
        /// A thing that stands once, with the list and the same.
        OfferedOne(One, usize, bool),
        Submit(Vec<usize>),
        Submitted(usize),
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
            // SAFETY: the stand in looks at nothing, and the mod looks before the first value alone, where the test put a key.
            let answer = unsafe { state(list, first_value(kind), 32, 33) };
            assert_eq!(answer, kind + 100, "the game's own answer");
        }
        draw_one(list);
        draw_a_house(list);
    }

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

    /// The first value a stretch tells its list with each state, which is a
    /// pipeline where it sets one.
    static FIRST_VALUE: AtomicUsize = AtomicUsize::new(0);

    /// The number of the table a stretch sets, nought for the value above.
    static TABLE_NUMBER: AtomicUsize = AtomicUsize::new(0);

    /// The same for a buffer of values.
    static VALUES_NUMBER: AtomicUsize = AtomicUsize::new(0);

    fn first_value(kind: usize) -> usize {
        let own = match kind {
            5 => VALUES_NUMBER.load(Ordering::Relaxed),
            6 => TABLE_NUMBER.load(Ordering::Relaxed),
            _ => 0,
        };
        if own == 0 {
            FIRST_VALUE.load(Ordering::Relaxed)
        } else {
            own
        }
    }

    /// The game's renderer, which has a material's table at the number 4 and
    /// a thing's own values at 2.
    static RENDERER: [u32; layout::RENDERER_MATERIAL / 4 + 1] = {
        let mut renderer = [0; layout::RENDERER_MATERIAL / 4 + 1];
        renderer[layout::RENDERER_MATERIAL / 4] = 4;
        renderer[layout::RENDERER_OWN_VALUES / 4] = 2;
        renderer
    };

    /// How many streams of corners a house has that a stretch draws behind
    /// its other draw, nought for no house.
    static STREAMS: AtomicUsize = AtomicUsize::new(0);

    fn draw_a_house(list: usize) {
        let streams = STREAMS.load(Ordering::Relaxed);
        let all = [&raw const MODEL, &raw const THINGS];
        let range = all[..streams].as_ptr_range();
        let views = Views {
            start: range.start,
            end: range.end,
        };
        if streams == 0 {
            return;
        }
        // SAFETY: the stand in looks at nothing, and the mod at the values above.
        unsafe { on_vertices(list, &raw const views) };
        // SAFETY: as above, and all numbers are handed on as they are.
        unsafe { on_one(list, 1_536, 1, 6, -5, 9) };
    }

    unsafe extern "system-unwind" fn one(
        list: usize,
        corners: u32,
        times: u32,
        first: u32,
        base: i32,
        first_time: u32,
    ) {
        tell(Told::GameDrawsOne(
            list,
            [corners, times, first, first_time],
            base,
        ));
    }

    /// A pipeline's place in the game's table, its key in the middle, and
    /// one of a plain key.
    type Entry = [u64; 3];
    static PLAIN: Entry = [0x55, 0, 0x66];

    /// The pipeline of an entry.
    fn pipeline(entry: &Entry) -> usize {
        expose(entry) + 8 + layout::PIPELINE_KEY_BEFORE
    }

    /// What a stretch tells these lists, each of them in turn, up to its draw.
    fn told_to(lists: &[usize]) -> Vec<Told> {
        let states = (0..STATES).flat_map(|kind| {
            let each = lists.iter();
            each.map(move |&list| Told::GameTells(kind, [list, first_value(kind), 32, 33]))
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

    unsafe extern "system-unwind" fn indices(list: usize, view: *const Indices) {
        // SAFETY: the test and the mod hand over live views alone.
        let view = unsafe { view.read() };
        tell(if view == INDICES_OF_IT {
            Told::GameSetsIndices(list)
        } else {
            Told::ModSetsIndices(list, view)
        });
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
            tell(Told::Offered(
                objects.map(<*mut c_void>::addr),
                call.each_eye,
            ));
            TAKES.load(Ordering::Relaxed)
        },
        one: |one, call| {
            tell(Told::OfferedOne(*one, call.list.addr(), call.each_eye));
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

    /// What the game's recording is handed for a stretch, all but the pass.
    fn stretch_of(list: usize, eleventh: usize) -> [usize; 11] {
        [expose(&RENDERER), 3, list, 5, 6, 7, 8, 9, 10, eleventh, 12]
    }

    /// Records one the way the game does.
    ///
    /// # Safety
    ///
    /// The pass, and the holder of the list where one stands in, have all
    /// that the mod reads.
    unsafe fn record_a_stretch(pass: *const u32, list: usize, eleventh: usize) {
        let [renderer, view, list, a5, a6, a7, a8, a9, a10, a11, a12] = stretch_of(list, eleventh);
        // SAFETY: as the caller's contract says, and the renderer has the number that is read.
        unsafe {
            on_record(
                renderer, pass, view, list, a5, a6, a7, a8, a9, a10, a11, a12,
            );
        };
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
            unsafe { record_a_stretch(raw, held_list, eleventh) };
        };
        let record = || record_with(11);
        let offered = |eleventh: usize, lists: &[usize]| {
            let mut told = vec![
                Told::Stretch(pass),
                Told::Enter(Stretch {
                    pass,
                    at: raw.addr(),
                    renderer: expose(&RENDERER),
                    list: 0x71,
                    values: 9,
                    opens: eleventh == 11,
                    view: 2,
                    both_eyes: false,
                }),
                Told::GameRecords(stretch_of(held_list, eleventh)),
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
                    by_number: false,
                    wind: None,
                }),
                Told::Offered([0x71, 0x72, 0x73], false),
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
        a_draw_is_told_with_what_its_key_says(held_list);
    }

    fn a_draw_is_told_with_what_its_key_says(held_list: usize) {
        for (both_eyes, key, each_eye) in [
            (true, layout::KEY_EACH_EYE | 5, true),
            (true, layout::KEY_EACH_EYE - 1, false),
            // where the pass draws one eye, no pipeline draws both
            (false, layout::KEY_EACH_EYE, false),
        ] {
            let (both, draw, each) = heard_of(held_list, both_eyes, key);
            assert_eq!((both, each, draw.by_number), (both_eyes, each_eye, false));
        }
        // a leaf cut out by its samples, in each of the kinds of pass there are
        let leaf = |pass: u64| pass << 21 | 2;
        for pass in 0..=0x7F {
            let by_number = (7..=10).contains(&pass);
            for beside in [0, layout::KEY_EACH_EYE | 1 << 28 | 0x18] {
                let (_, heard, _) = heard_of(held_list, false, leaf(pass) | beside);
                assert_eq!(heard.by_number, by_number, "a pass of the kind {pass}");
            }
        }
        for other_cut in [0, 1, 3, 4, 6] {
            let key = leaf(8) & !7 | other_cut;
            let (both, heard, each) = heard_of(held_list, false, key);
            assert_eq!((both, each, heard.by_number), (false, false, false));
        }
        a_plant_is_told_with_its_material(held_list);
    }

    fn a_plant_is_told_with_its_material(held_list: usize) {
        let wind_of = |key| heard_of(held_list, false, key).1.wind;
        // the kind of program of its own stands from bit 13 on, its number from 16 on
        let program = |number: u64| 7 << 13 | number << 16;
        // a table under another number is none of a material's
        assert_eq!(wind_of(program(11)), None);
        TABLE_NUMBER.store(9, Ordering::Relaxed);
        assert_eq!(wind_of(program(11)), None);
        // the upper half of the number means nothing
        TABLE_NUMBER.store(0x5_0000_0004, Ordering::Relaxed);
        for number in 0..=0x1F {
            let expected = [11, 13].contains(&number).then_some(32);
            for beside in [0, 0x7F << 21 | 0x1FFF] {
                let heard = wind_of(program(number) | beside);
                assert_eq!(heard, expected, "the program {number}");
            }
        }
        for other_kind in 0..7 {
            assert_eq!(wind_of(program(11) & !(7 << 13) | other_kind << 13), None);
        }
        TABLE_NUMBER.store(0, Ordering::Relaxed);
        // what one stretch set is gone in the next
        assert_eq!(wind_of(program(11)), None);
        a_draw_of_depth_alone_goes_by_the_second_list(held_list);
    }

    /// What reaches the game's functions for the draw of a stretch of a pass
    /// of this kind, with a pipeline of this key.
    fn drawn_with(list: usize, kind: u32, key: u64) -> Vec<Told> {
        let mut raw = a_pass();
        raw[0] = kind;
        let entry = [0x55, key, 0x66];
        FIRST_VALUE.store(pipeline(&entry), Ordering::Relaxed);
        let mut told = told_by(|| {
            // SAFETY: the pass, the list's holder and the key have all that is looked at.
            unsafe { record_a_stretch(raw.as_ptr(), list, 11) };
        });
        FIRST_VALUE.store(pipeline(&PLAIN), Ordering::Relaxed);
        let is_offer = |told: &Told| matches!(told, Told::Offered(..));
        let offered = told.iter().position(is_offer).unwrap();
        told.drain(..=offered);
        told.truncate(told.len() - 2);
        told
    }

    fn a_draw_of_depth_alone_goes_by_the_second_list(list: usize) {
        let [signature, commands] = *HELD.lock().unwrap();
        let draw = || Told::GameDraws(list, signature, commands, 64, 3);
        let by_the_game_s = [draw()];
        let second = Indices {
            at: 0x1060,
            ..INDICES_OF_IT
        };
        let by_the_second = [
            Told::ModSetsIndices(list, second),
            draw(),
            Told::GameSetsIndices(list),
        ];
        // as long as the model has none
        assert_eq!(drawn_with(list, 6, 0), by_the_game_s);
        let own = INDICES_OF_IT.bytes;
        let with = |second| model_lists::Behind {
            own,
            second,
            boxes: None,
        };
        model_lists::remember(INDICES_OF_IT.at, with(false));
        assert_eq!(drawn_with(list, 6, 0), by_the_game_s);
        model_lists::remember(INDICES_OF_IT.at, with(true));
        // the depth, the sun's shadows and nothing else, the main pass, the
        // mirrors and the pictures for the reflections among it
        for kind in 0..=20 {
            let told = drawn_with(list, kind, 0);
            if [0, 1, 6, 7].contains(&kind) {
                assert_eq!(told, by_the_second, "a pass of the kind {kind}");
            } else {
                assert_eq!(told, by_the_game_s, "a pass of the kind {kind}");
            }
        }
        // the one program that places its corners by the tangent
        for number in 0..=0x1F {
            let told = drawn_with(list, 6, 7 << 13 | number << 16);
            if number == 2 {
                assert_eq!(told, by_the_game_s);
            } else {
                assert_eq!(told, by_the_second, "the program {number}");
            }
        }
        // its number means another one where the kind is another
        for other_kind in 0..7 {
            let told = drawn_with(list, 6, other_kind << 13 | 2 << 16);
            assert_eq!(told, by_the_second, "the kind {other_kind}");
        }
        model_lists::rest(true);
        assert_eq!(drawn_with(list, 6, 0), by_the_game_s);
        model_lists::rest(false);
        assert_eq!(drawn_with(list, 6, 0), by_the_second);
        a_house_is_offered_where_its_program_is_the_plain_one(list);
    }

    /// Whether the house of a stretch is offered to the one who stands in,
    /// and whether the game draws it itself. The stretch is of a pass that
    /// draws both eyes at once or one, with a pipeline of this key.
    fn house_with(list: usize, both_eyes: bool, key: u64) -> (Option<(One, bool)>, bool) {
        let mut raw = a_pass();
        raw[layout::PASS_BOTH_EYES / 4] = u32::from(both_eyes) << (layout::PASS_BOTH_EYES % 4 * 8);
        let entry = [0x55, key, 0x66];
        FIRST_VALUE.store(pipeline(&entry), Ordering::Relaxed);
        let told = told_by(|| {
            // SAFETY: the pass, the list's holder and the key have all that is looked at.
            unsafe { record_a_stretch(raw.as_ptr(), list, 11) };
        });
        FIRST_VALUE.store(pipeline(&PLAIN), Ordering::Relaxed);
        let offered = told.iter().find_map(|told| {
            if let Told::OfferedOne(one, 0x71, each_eye) = told {
                Some((*one, *each_eye))
            } else {
                None
            }
        });
        let as_asked = Told::GameDrawsOne(list, [1_536, 1, 6, 9], -5);
        (offered, told.contains(&as_asked))
    }

    fn a_house_is_offered_where_its_program_is_the_plain_one(list: usize) {
        let house = One {
            pass: Pass {
                kind: 7,
                picture: [1, 2, 1920, 1080],
            },
            indices: INDICES_OF_IT,
            model: MODEL,
            asked: Asked {
                corners: 1_536,
                times: 1,
                first: 6,
                base: -5,
                first_time: 9,
            },
            values: 32,
            by_number: false,
        };
        let is_the_game_s = (None, true);
        STREAMS.store(1, Ordering::Relaxed);
        // values under another number are none of a thing's own
        assert_eq!(house_with(list, false, 0), is_the_game_s);
        VALUES_NUMBER.store(3, Ordering::Relaxed);
        assert_eq!(house_with(list, false, 0), is_the_game_s);
        // the upper half of the number means nothing
        VALUES_NUMBER.store(0x5_0000_0002, Ordering::Relaxed);
        for takes in [true, false] {
            TAKES.store(takes, Ordering::Relaxed);
            let offered = Some((house, false));
            assert_eq!(house_with(list, false, 0), (offered, !takes));
        }
        TAKES.store(true, Ordering::Relaxed);
        // the kinds with bones, with a list of things and with a program of their own
        for kind in 0..8 {
            for beside in [0, 0x7F << 21 | 0x1FFF, 2 << 16] {
                let (offered, by_the_game) = house_with(list, false, kind << 13 | beside);
                let known = [0, 4, 5, 6].contains(&kind);
                assert_eq!(offered.is_some(), known, "the kind {kind}");
                assert_eq!(by_the_game, !known, "the kind {kind}");
            }
        }
        let each_eye = |both_eyes, key| house_with(list, both_eyes, key).0.unwrap().1;
        assert!(each_eye(true, layout::KEY_EACH_EYE));
        assert!(!each_eye(true, 0) && !each_eye(false, layout::KEY_EACH_EYE));
        let (leaf, _) = house_with(list, false, 8 << 21 | 2).0.unwrap();
        let by_number = One {
            by_number: true,
            ..house
        };
        assert_eq!(leaf, by_number);
        // a second stream has the bones of a car or a list of places
        STREAMS.store(2, Ordering::Relaxed);
        assert_eq!(house_with(list, false, 0), is_the_game_s);

        // outside of a pass it is the game's too
        STREAMS.store(1, Ordering::Relaxed);
        let told = told_by(|| draw_a_house(list));
        let as_asked = Told::GameDrawsOne(list, [1_536, 1, 6, 9], -5);
        assert_eq!(told, [Told::GameSetsVertices(list), as_asked]);
        // and what one stretch set is gone in the next
        VALUES_NUMBER.store(0, Ordering::Relaxed);
        assert_eq!(house_with(list, false, 0), is_the_game_s);
        STREAMS.store(0, Ordering::Relaxed);
    }

    /// Records a stretch of a pass that draws both eyes at once or one, with
    /// a pipeline of this key. Answers what whoever stands in heard, whether
    /// the pass draws both, its draw, and whether that does.
    fn heard_of(list: usize, both_eyes: bool, key: u64) -> (bool, Draw, bool) {
        let mut raw = a_pass();
        raw[layout::PASS_BOTH_EYES / 4] = u32::from(both_eyes) << (layout::PASS_BOTH_EYES % 4 * 8);
        let entry = [0x55, key, 0x66];
        FIRST_VALUE.store(pipeline(&entry), Ordering::Relaxed);
        let told = told_by(|| {
            // SAFETY: the pass, the list's holder and the key have all that is looked at.
            unsafe { record_a_stretch(raw.as_ptr(), list, 11) };
        });
        FIRST_VALUE.store(pipeline(&PLAIN), Ordering::Relaxed);
        let [_, Told::Enter(stretch), ..] = &told[..] else {
            panic!("the stretch is told right behind its pass, {told:?}");
        };
        let offered = told.windows(2).find_map(|told| {
            if let [Told::Draw(draw), Told::Offered(_, each_eye)] = told {
                Some((*draw, *each_eye))
            } else {
                None
            }
        });
        let (draw, each_eye) = offered.unwrap();
        (stretch.both_eyes, draw, each_eye)
    }

    /// A pass of the game's, the third view of its frame.
    fn a_pass() -> [u32; layout::PASS_BOTH_EYES / 4 + 1] {
        let mut pass = [0; layout::PASS_BOTH_EYES / 4 + 1];
        pass[0] = 7;
        pass[layout::PASS_PICTURE / 4..][..4].copy_from_slice(&[1, 2, 1920, 1080]);
        pass[layout::PASS_VIEW / 4] = 2;
        pass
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
            one,
            indices,
            vertices,
            states: STATES_OF_IT,
            submit,
            listener: OnceLock::from(listener),
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(
            install(listener),
            Err(InstallError::AlreadyInstalled)
        ));
        FIRST_VALUE.store(pipeline(&PLAIN), Ordering::Relaxed);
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

        let raw = a_pass();
        // SAFETY: the pass above has all the mod reads, and the stand in looks at none of it.
        unsafe { record_a_stretch(raw.as_ptr(), 4, 11) };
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
            by_number: false,
            wind: None,
        };
        let mut expected = vec![Told::Stretch(pass), Told::GameRecords(stretch_of(4, 11))];
        expected.extend(told_to(&[4]));
        expected.extend([Told::Draw(told), draws, Told::Recorded(pass, true)]);
        assert_eq!(*TOLD.lock().unwrap(), expected);
        TOLD.lock().unwrap().clear();

        // the pass is over once its recording is
        draw_one(4);
        assert_eq!(*TOLD.lock().unwrap(), game_s());

        who_stands_in_draws_and_submits_in_the_game_s_place(raw.as_ptr(), pass);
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
