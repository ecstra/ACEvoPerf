//! The draws of each pass on their way into a command list, at each known
//! build's own spots. Several of the game's threads record one pass at once,
//! each a stretch of its draws, so all that is kept here belongs to the
//! thread that records.
//!
//! Only draws whose number the card works out itself are told of. They are
//! what stands in many places, trees, grass and most props.

use std::cell::Cell;
use std::sync::OnceLock;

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

/// The start and the end of pointers to the views of the vertices.
#[repr(C)]
struct Views {
    start: *const *const Vertices,
    end: *const *const Vertices,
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
}

struct Installed {
    record: Record,
    draw: DrawMany,
    indices: SetIndices,
    vertices: SetVertices,
    listener: Listener,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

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
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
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
        listener,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (record, draw): (Record, DrawMany) = (on_record, on_draw);
    let (indices, vertices): (SetIndices, SetVertices) = (on_indices, on_vertices);
    // the pass comes last, since the others do nothing outside of one
    for (thunk, ours) in [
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
    let thunks = [&draws.record, &draws.draw, &draws.indices, &draws.vertices];
    for thunk in thunks {
        image.check(&[(thunk.at, &thunk.jump), (thunk.function, thunk.bytes)])?;
    }
    image.check(&[
        (draws.kind, &draws.kind_bytes),
        (draws.picture, &draws.picture_bytes),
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
    guard((), || (installed.listener.stretch)(&own));
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe {
        (installed.record)(
            renderer, pass, view, list, a5, a6, a7, a8, a9, a10, a11, a12,
        );
    };
    PASS.set(before);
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
        guard((), || (installed.listener.draw)(&draw));
    }
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.draw)(list, signature, commands, at, most) };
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

    fn draw_one(list: usize) {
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
        // SAFETY: neither looks at more than the numbers.
        unsafe { on_draw(list, 21, 22, 64, 3) };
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
            listener,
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
