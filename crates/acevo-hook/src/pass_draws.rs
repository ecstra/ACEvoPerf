//! The draws of each pass on their way into a command list, at each known
//! build's own spots. Several of the game's threads record one pass at once,
//! each a stretch of its draws, so all that is kept here belongs to the
//! thread that records.
//!
//! Only draws whose number the card works out itself are told of. They are
//! what stands in many places, trees, grass and most props.
//!
//! One part of the mod may stand in for the game at such draws, and put a
//! list of its own among those the game hands the card for a frame.

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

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

/// A holder of a list, as far as the game looks into it on the way to the
/// card.
#[repr(C)]
struct Holder {
    unused: usize,
    list: usize,
}

const _: () = assert!(std::mem::offset_of!(Holder, list) == layout::LIST_DIRECT);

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
}

/// A stretch of a pass on its way into a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stretch {
    pub(crate) pass: Pass,
    pub(crate) renderer: usize,
    /// Direct3D's list.
    pub(crate) list: usize,
    /// Where the card's addresses of the pass's own values stand.
    pub(crate) values: usize,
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
    /// A thread starts a stretch and is done with it.
    pub(crate) enter: fn(&Stretch),
    pub(crate) leave: fn(),
    /// Records something in a draw's place, or answers no and the game draws.
    pub(crate) draw: fn(&Draw, &Call) -> bool,
    /// These lists of Direct3D's go to the card. Answers before which of them
    /// a list of its own goes, and that list.
    pub(crate) submit: fn(&[usize]) -> Option<(usize, *mut c_void)>,
    /// They went, that list among them, on this queue of Direct3D's.
    pub(crate) submitted: fn(*mut c_void),
}

struct Installed {
    record: Record,
    draw: DrawMany,
    indices: SetIndices,
    vertices: SetVertices,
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
    let installed = Installed {
        // SAFETY: the start of the game's function, whose bytes are checked above, and whose three callers hand it these twelve values.
        record: unsafe { std::mem::transmute::<usize, Record>(address(&draws.record)?) },
        // SAFETY: the start of the game's function, whose bytes checked above take these five values.
        draw: unsafe { std::mem::transmute::<usize, DrawMany>(address(&draws.draw)?) },
        // SAFETY: as above, with the list and the view alone.
        indices: unsafe { std::mem::transmute::<usize, SetIndices>(address(&draws.indices)?) },
        // SAFETY: as above, with the list and the pointers' start and end.
        vertices: unsafe { std::mem::transmute::<usize, SetVertices>(address(&draws.vertices)?) },
        // SAFETY: the start of the game's function, whose bytes checked above take the queue and the lists' start and end alone.
        submit: unsafe { std::mem::transmute::<usize, Submit>(address(&draws.submit)?) },
        listener: OnceLock::new(),
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (record, draw): (Record, DrawMany) = (on_record, on_draw);
    let (indices, vertices): (SetIndices, SetVertices) = (on_indices, on_vertices);
    let submit: Submit = on_submit;
    // the pass comes last, since the others do nothing outside of one
    for (thunk, ours) in [
        (&draws.submit, submit as usize),
        (&draws.indices, indices as usize),
        (&draws.vertices, vertices as usize),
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
    ];
    for thunk in thunks {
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
    ])
}

/// Points the thunk's jump at `ours`.
fn take_over(image: Image, thunk: &Thunk, ours: usize) -> Result<(), PatchError> {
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
    let before = PASS.get();
    // SAFETY: the pass is the game's, which its own function is about to read at the same places.
    let own = unsafe { read_pass(pass) };
    PASS.set(Some(own));
    if let Some(listener) = installed.listener.get() {
        guard((), || (listener.stretch)(&own));
    }
    let stand_in = STAND_IN.get();
    if let Some(stand_in) = stand_in {
        let stretch = Stretch {
            pass: own,
            renderer,
            // SAFETY: the list is the game's, which it is about to record into through the same pointer.
            list: unsafe { held(list, layout::LIST_DIRECT) },
            values: a9,
        };
        guard((), || (stand_in.enter)(&stretch));
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe {
        (installed.record)(
            renderer, pass, view, list, a5, a6, a7, a8, a9, a10, a11, a12,
        );
    };
    if let Some(stand_in) = stand_in {
        guard((), || (stand_in.leave)());
    }
    PASS.set(before);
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
    let own = STAND_IN.get().and_then(|stand_in| {
        // SAFETY: the holders are the game's, which its own function reads at the same places next.
        let (holders, direct) = unsafe { read_lists(lists) };
        let (before, list) = guard(None, || (stand_in.submit)(&direct))?;
        Some((stand_in, holders, before, list))
    });
    let Some((stand_in, mut holders, before, list)) = own else {
        // SAFETY: the game's own function with the arguments the game passed.
        return unsafe { (installed.submit)(queue, lists) };
    };
    let holder = Holder {
        unused: 0,
        list: list.expose_provenance(),
    };
    let place = before.min(holders.len());
    holders.insert(place, (&raw const holder).expose_provenance());
    let range = holders.as_ptr_range();
    let all = Lists {
        start: range.start,
        end: range.end,
    };
    // SAFETY: the game's own function with its queue and its lists, and one more whose holder has the only thing it reads and outlives the call.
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

    use super::*;

    #[derive(Debug, PartialEq)]
    enum Told {
        Stretch(Pass),
        Draw(Draw),
        GameRecords([usize; 11]),
        GameDraws(usize, usize, usize, u64, u32),
        GameSetsIndices(usize),
        GameSetsVertices(usize),
        GameSubmits(usize, Vec<usize>),
        Enter(Stretch),
        Leave,
        /// The list, the signature and the buffer of commands of a draw.
        Offered([usize; 3]),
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
        draw_one(list);
    }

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
        enter: |stretch| tell(Told::Enter(*stretch)),
        leave: || tell(Told::Leave),
        draw: |_, call| {
            let objects = [call.list, call.signature, call.commands];
            tell(Told::Offered(objects.map(<*mut c_void>::addr)));
            TAKES.load(Ordering::Relaxed)
        },
        submit: |lists| {
            tell(Told::Submit(lists.to_vec()));
            let own = (1, ptr::without_provenance_mut(0x99));
            TAKES.load(Ordering::Relaxed).then_some(own)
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
        let list = Holder {
            unused: 1,
            list: 0x71,
        };
        let (signature, commands) = ([0x72_usize], [1, 2, 0x73_usize]);
        let (held_list, held) = (expose(&list), [expose(&signature), expose(&commands)]);
        *HELD.lock().unwrap() = held;
        assert!(STAND_IN.set(STANDS_IN).is_ok());
        let record = || {
            // SAFETY: the pass and the holders above have all that is looked at.
            unsafe { on_record(1, raw, 3, held_list, 5, 6, 7, 8, 9, 10, 11, 12) };
        };
        let stretch = Stretch {
            pass,
            renderer: 1,
            list: 0x71,
            values: 9,
        };
        let offered = || {
            vec![
                Told::Stretch(pass),
                Told::Enter(stretch),
                Told::GameRecords([1, 3, held_list, 5, 6, 7, 8, 9, 10, 11, 12]),
                Told::GameSetsVertices(held_list),
                Told::GameSetsIndices(held_list),
                Told::Draw(Draw {
                    pass,
                    indices: INDICES_OF_IT,
                    model: MODEL,
                    things: THINGS,
                    at: 64,
                    most: 3,
                }),
                Told::Offered([0x71, 0x72, 0x73]),
            ]
        };
        let mut taken = offered();
        taken.push(Told::Leave);
        assert_eq!(told_by(record), taken);

        let other = Holder {
            unused: 1,
            list: 0x74,
        };
        let holders = [held_list, expose(&other)];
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
                Told::GameSubmits(expose(&queue), vec![0x71, 0x99, 0x74]),
                Told::Submitted(direct),
            ];
            assert_eq!(told_by(|| submit(&queue)), expected);
        }

        // what it does not take stays the game's
        TAKES.store(false, Ordering::Relaxed);
        let mut left = offered();
        let [signature, commands] = held;
        left.push(Told::GameDraws(held_list, signature, commands, 64, 3));
        left.push(Told::Leave);
        assert_eq!(told_by(record), left);
        let queue = [0x81, 0x82];
        let expected = [
            Told::Submit(vec![0x71, 0x74]),
            Told::GameSubmits(expose(&queue), vec![0x71, 0x74]),
        ];
        assert_eq!(told_by(|| submit(&queue)), expected);
    }

    #[test]
    fn a_draw_is_told_with_its_pass_and_buffers_and_the_game_s_calls_go_on() {
        let listener = Listener {
            stretch: |pass| tell(Told::Stretch(*pass)),
            draw: |draw| tell(Told::Draw(*draw)),
        };
        let installed = Installed {
            record,
            draw,
            indices,
            vertices,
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

        let mut pass = [0_u32; layout::PASS_PICTURE / 4 + 4];
        pass[0] = 7;
        pass[layout::PASS_PICTURE / 4..].copy_from_slice(&[1, 2, 1920, 1080]);
        // SAFETY: the pass above has all the mod reads, and the stand in looks at none of it.
        unsafe { on_record(1, pass.as_ptr(), 3, 4, 5, 6, 7, 8, 9, 10, 11, 12) };
        let raw = pass;
        let pass = Pass {
            kind: 7,
            picture: [1, 2, 1920, 1080],
        };
        let [set_vertices, set_indices, draws] = game_s();
        let told = Draw {
            pass,
            indices: INDICES_OF_IT,
            model: MODEL,
            things: THINGS,
            at: 64,
            most: 3,
        };
        assert_eq!(
            *TOLD.lock().unwrap(),
            [
                Told::Stretch(pass),
                Told::GameRecords([1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]),
                set_vertices,
                set_indices,
                Told::Draw(told),
                draws,
            ]
        );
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
