//! Stands where the game has a pipeline made, a finished set of shaders with
//! all that says how it draws, at each known build's own spot. Whoever
//! installs this may answer one that is finished already and hears of every
//! one the game had to have made.

mod library;
mod name;
#[cfg(any(test, feature = "software-gpu"))]
pub mod sample;

use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr::{self, NonNull};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use acevo_sys::d3d12::pipelines::{
    D3D12_SHADER_CACHE_CONTROL_FLAG_DISABLE,
    D3D12_SHADER_CACHE_KIND_FLAG_IMPLICIT_D3D_CACHE_FOR_DRIVER,
    D3D12_SHADER_CACHE_KIND_FLAG_IMPLICIT_D3D_CONVERSIONS,
    D3D12_SHADER_CACHE_KIND_FLAG_IMPLICIT_DRIVER_MANAGED, D3d12PipelineStateStreamDesc,
    ID3d12Device9Vtbl, IID_ID3D12_DEVICE9,
};
use acevo_sys::game::{self, pipelines::layout};

use crate::gpu_timer::com::{Owned, query, vtbl};
use crate::guard::guard;
use crate::pass_draws::take_over;
use crate::patch::{Image, PatchError};
pub use library::{Library, LibraryError};

/// The longest row of parts taken as such, in bytes, well past what every part
/// Direct3D knows takes once.
const LONGEST: usize = 1 << 13;

/// Makes the room for the pipeline its answer.
type Make =
    unsafe extern "system-unwind" fn(room: usize, device: usize, description: usize) -> usize;

/// A finished pipeline.
pub struct Pipeline(Owned);

/// A pipeline the game asks for right now, on the thread that asks.
pub struct Asked<'a> {
    name: Option<u64>,
    device: NonNull<c_void>,
    parts: D3d12PipelineStateStreamDesc,
    _row: PhantomData<&'a [u64]>,
}

impl<'a> Asked<'a> {
    /// Reads what is asked of Direct3D's `device`, or answers nothing where
    /// there is no device. The row of parts ends where its last part does,
    /// which may be in the middle of a word.
    ///
    /// # Safety
    ///
    /// The device is alive and makes pipelines from rows of parts, and so many
    /// bytes from `row` on are one it makes a pipeline from, with what they
    /// point to alive for as long as this value.
    unsafe fn of(device: *mut c_void, row: *const u8, bytes: usize) -> Option<Asked<'a>> {
        let device = NonNull::new(device)?;
        let name = if row.is_null() || bytes > LONGEST {
            None
        } else {
            let mut words = vec![0_u64; bytes.div_ceil(size_of::<u64>())];
            // SAFETY: so many bytes are there, as the caller's contract says, and the words are as many or more.
            unsafe { row.copy_to(words.as_mut_ptr().cast(), bytes) };
            // SAFETY: as the caller's contract says.
            unsafe { name::of(&words) }
        };
        Some(Asked {
            name,
            device,
            parts: D3d12PipelineStateStreamDesc {
                bytes,
                parts: row.cast(),
            },
            _row: PhantomData,
        })
    }

    /// The same number for the same pipeline in every run, by all it is made
    /// of but its root signature, or nothing where a part of it is unknown.
    pub fn name(&self) -> Option<u64> {
        self.name
    }

    /// Has Direct3D make it, as the game does.
    #[cfg(any(test, feature = "software-gpu"))]
    pub fn make(&self) -> Option<Pipeline> {
        use acevo_sys::d3d12::IID_ID3D12_PIPELINE_STATE;
        use acevo_sys::d3d12::pipelines::ID3d12Device2Vtbl;

        let device = self.device.as_ptr();
        let mut out = ptr::null_mut();
        // SAFETY: the device is live and has this interface, by the contract of `of`.
        let table = unsafe { vtbl::<ID3d12Device2Vtbl>(device) };
        // SAFETY: the description points to what lives as long as this value, and the id and the out pointer outlive the call.
        let result = unsafe {
            (table.create_pipeline_state)(
                device,
                &raw const self.parts,
                &IID_ID3D12_PIPELINE_STATE,
                &raw mut out,
            )
        };
        if result < 0 {
            None
        } else {
            Owned::from_out(out).map(Pipeline)
        }
    }
}

/// What the game gets for one it asks for.
pub enum Answer {
    /// This one, and the game has none made.
    Finished(Pipeline),
    /// One it has made itself. `made` hears whether it is to be kept.
    Make { keep: bool },
}

/// Who has the finished ones. Both are called on the threads the game makes
/// its pipelines on.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub find: fn(&Asked) -> Answer,
    /// The game had this one made, which took so long, and what `find` said.
    pub made: fn(&Asked, &Pipeline, Duration, bool),
}

/// Why the game has every pipeline made by itself.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} makes its shaders ready")]
    NotOnThisBuild(&'static str),
    #[error("the making of shaders is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

struct Installed {
    make: Make,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Hears whether the driver's own store was switched off, once it was tried.
static WITHOUT_STORE: OnceLock<fn(bool)> = OnceLock::new();
static SWITCHED: AtomicBool = AtomicBool::new(false);

/// Checks the build and every byte, then asks `policy` for each pipeline.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let places = build
        .pipelines
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let thunk = &places.make;
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    image.check(&[
        (thunk.at, &thunk.jump),
        (thunk.function, thunk.bytes),
        places.create,
    ])?;
    let make = image
        .address(thunk.function)
        .ok_or(PatchError::OutOfReach)?;
    let installed = Installed {
        // SAFETY: the start of the game's function, whose bytes checked above take these three values and answer the first.
        make: unsafe { std::mem::transmute::<usize, Make>(make) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Make = on_make;
    take_over(image, thunk, ours as usize)?;
    Ok(())
}

/// Has the driver go without the shaders it finished before, from the first
/// pipeline of this run on, as if it had lost them. Windows allows it only in
/// its developer mode, and `hear` is told whether it did. It is for a
/// development build, whose starts are to be slow on purpose.
pub fn go_without_the_driver_s_store(hear: fn(bool)) {
    // the first one asked for stays
    WITHOUT_STORE.get_or_init(|| hear);
}

fn switch_store_off(device: NonNull<c_void>) -> bool {
    let Some(device) = query(device.as_ptr(), &IID_ID3D12_DEVICE9) else {
        return false;
    };
    // SAFETY: the device answered to this interface.
    let table = unsafe { vtbl::<ID3d12Device9Vtbl>(device.as_ptr()) };
    let kinds = D3D12_SHADER_CACHE_KIND_FLAG_IMPLICIT_D3D_CACHE_FOR_DRIVER
        | D3D12_SHADER_CACHE_KIND_FLAG_IMPLICIT_D3D_CONVERSIONS
        | D3D12_SHADER_CACHE_KIND_FLAG_IMPLICIT_DRIVER_MANAGED;
    // SAFETY: the device is live, and the call takes nothing but numbers.
    let result = unsafe {
        (table.shader_cache_control)(
            device.as_ptr(),
            kinds,
            D3D12_SHADER_CACHE_CONTROL_FLAG_DISABLE,
        )
    };
    result >= 0
}

/// The game asks for a pipeline.
unsafe extern "system-unwind" fn on_make(room: usize, device: usize, description: usize) -> usize {
    let Some(own) = INSTALLED.get() else {
        return room;
    };
    // SAFETY: the device and the description are the game's, whose own function reads the same places.
    let asked = guard(None, || unsafe { read(device, description) });
    let answer = asked.as_ref().map(|asked| {
        guard(Answer::Make { keep: false }, || {
            if let Some(hear) = WITHOUT_STORE.get()
                && !SWITCHED.swap(true, Ordering::Relaxed)
            {
                hear(switch_store_off(asked.device));
            }
            (own.policy.find)(asked)
        })
    });
    let keep = match answer {
        Some(Answer::Finished(pipeline)) => {
            let own = pipeline.0.leak();
            // SAFETY: the room is the caller's own for the pointer, which the game's function would write there, and nothing it has to give back is in it before.
            unsafe { ptr::with_exposed_provenance_mut::<*mut c_void>(room).write(own) };
            return room;
        }
        Some(Answer::Make { keep }) => keep,
        None => false,
    };
    let start = Instant::now();
    // SAFETY: the game's own function with the arguments the game passed. It throws where Direct3D refuses, which goes on to the game's caller.
    let answer = unsafe { (own.make)(room, device, description) };
    let took = start.elapsed();
    if let Some(asked) = &asked {
        guard((), || {
            // SAFETY: the game's function wrote its pipeline there.
            let state = unsafe { ptr::with_exposed_provenance::<*mut c_void>(room).read() };
            if let Some(state) = NonNull::new(state) {
                (own.policy.made)(asked, &Pipeline(Owned::add_ref(state)), took, keep);
            }
        });
    }
    answer
}

/// What the game asks for, without a name where it is not as the mod knows it.
///
/// # Safety
///
/// The device and the description are the game's, alive for as long as the
/// answer is used.
unsafe fn read<'a>(device: usize, description: usize) -> Option<Asked<'a>> {
    // SAFETY: as the caller's contract says, the pointer to Direct3D's device stands there.
    let direct = unsafe {
        ptr::with_exposed_provenance::<*mut c_void>(device + layout::DEVICE_DIRECT).read()
    };
    let [start, end] = layout::PARTS.map(|at| {
        // SAFETY: as above, for the start and the end of the parts.
        unsafe { ptr::with_exposed_provenance::<*const u8>(description + at).read() }
    });
    // one that ends before it starts is longer than any
    let bytes = end.addr().wrapping_sub(start.addr());
    // SAFETY: the game is about to have a pipeline made by this very device, from the bytes between the start and the end.
    unsafe { Asked::of(direct, start, bytes) }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::sample::{Card, Row, at};
    use super::*;

    /// The made up game's own function has Direct3D make it, or writes nothing
    /// where the test wants a failure.
    extern "system-unwind" fn game_makes(room: usize, device: usize, description: usize) -> usize {
        CALLED.lock().unwrap().push("made by the game");
        // SAFETY: the test hands on a device and a description of its own.
        let pipeline = unsafe { read(device, description) }.and_then(|asked| asked.make());
        let state = pipeline.map_or(ptr::null_mut(), |pipeline| pipeline.0.leak());
        // SAFETY: as above, for the room.
        unsafe { ptr::with_exposed_provenance_mut::<*mut c_void>(room).write(state) };
        room
    }

    static CALLED: Mutex<Vec<&str>> = Mutex::new(Vec::new());
    static LIBRARY: Mutex<Option<Library>> = Mutex::new(None);

    fn find(asked: &Asked) -> Answer {
        let mut library = LIBRARY.lock().unwrap();
        let library = library.get_or_insert_with(|| Library::open(asked, Vec::new()).unwrap());
        let Some(name) = asked.name() else {
            CALLED.lock().unwrap().push("no name");
            return Answer::Make { keep: false };
        };
        match library.load(&name.to_string(), asked) {
            Some(pipeline) => {
                CALLED.lock().unwrap().push("found");
                Answer::Finished(pipeline)
            }
            None => Answer::Make { keep: true },
        }
    }

    fn made(asked: &Asked, pipeline: &Pipeline, _: Duration, keep: bool) {
        if !keep {
            CALLED.lock().unwrap().push("not kept");
            return;
        }
        let name = asked.name().unwrap().to_string();
        let library = LIBRARY.lock().unwrap();
        assert!(library.as_ref().unwrap().store(&name, asked, pipeline));
        CALLED.lock().unwrap().push("kept");
    }

    fn ask(device: *mut c_void, row: &Row) -> *mut c_void {
        ask_without(0, device, row)
    }

    /// The device and the description as the game has them around Direct3D's.
    /// The row ends so many bytes before its last word does.
    fn ask_without(last: u64, device: *mut c_void, row: &Row) -> *mut c_void {
        let device = [0, 0, 0, at(device)];
        let parts = row.0.as_ptr_range();
        let description = [0, at(parts.start), at(parts.end) - last];
        // what stood in the room before is no pipeline
        let mut room = ptr::without_provenance_mut::<c_void>(7);
        let place = (&raw mut room).expose_provenance();
        let [device, description] =
            [device.as_ptr(), description.as_ptr()].map(<*const u64>::expose_provenance);
        // SAFETY: the room, the device and the description are the test's own, laid out as the game's.
        let answer = unsafe { on_make(place, device, description) };
        assert_eq!(answer, place);
        room
    }

    #[test]
    fn a_pipeline_is_made_once_and_found_from_then_on() {
        let make: Make = game_makes;
        let policy = Policy { find, made };
        assert!(INSTALLED.set(Installed { make, policy }).is_ok());
        let card = Card::new().unwrap();
        let device = card.device.as_ptr();
        let row = card.sample(0).row;
        let took = || std::mem::take(&mut *CALLED.lock().unwrap());
        let first = ask(device, &row);
        assert_eq!(took(), ["made by the game", "kept"]);
        let second = ask(device, &row);
        assert_eq!(took(), ["found"]);
        assert_ne!(ask(device, &card.sample(1).row), second);
        assert_eq!(took(), ["made by the game", "kept"]);
        // the game's rows end where their last part does, in the middle of a
        // word, as all with a pixel program do
        assert!(!ask_without(4, device, &row).is_null());
        assert_eq!(took(), ["found"]);
        assert!(!ask_without(4, device, &card.sample(2).row).is_null());
        assert_eq!(took(), ["made by the game", "kept"]);
        // each is a pipeline of its own right, which the game gives back once
        for state in [first, second] {
            assert!(!state.is_null() && state.addr() != 7);
            assert_eq!(com_kind(state), Some(true));
        }
        // one the mod cannot name is the game's alone, and so is one that
        // Direct3D refuses
        let unknown = row.clone().small(99, &[0]);
        assert!(ask(device, &unknown).is_null());
        assert_eq!(took(), ["no name", "made by the game"]);
        let refused = row.clone().small(17, &[3, 9]);
        assert!(ask(device, &refused).is_null());
        assert_eq!(took(), ["made by the game"]);
        // where there is no device the mod asks nobody
        assert!(ask(ptr::null_mut(), &row).is_null());
        assert_eq!(took(), ["made by the game"]);
    }

    /// Whether it answers to the interface of a pipeline.
    fn com_kind(state: *mut c_void) -> Option<bool> {
        let state = Owned::from_out(state)?;
        Some(query(state.as_ptr(), &acevo_sys::d3d12::IID_ID3D12_PIPELINE_STATE).is_some())
    }

    #[test]
    fn a_description_that_is_not_as_known_is_left_alone() {
        let card = Card::new().unwrap();
        let row = card.sample(0).row;
        let whole = row.0.as_ptr_range();
        let own = |start: u64, end: u64| {
            let device = [0, 0, 0, at(card.device.as_ptr())];
            let description = [0, start, end];
            // SAFETY: both are the test's own and laid out as the game's.
            unsafe {
                read(
                    device.as_ptr().expose_provenance(),
                    description.as_ptr().expose_provenance(),
                )
            }
            .unwrap()
            .name()
        };
        let [start, end] = [at(whole.start), at(whole.end)];
        assert!(own(start, end).is_some());
        // the last part fills half of its last word
        assert_eq!(own(start, end - 4), own(start, end));
        assert_eq!(own(start, end - 8), None);
        assert_eq!(own(0, 0), None);
        assert_eq!(own(end, start), None);
        assert_eq!(own(start, start + (1 << 13) + 1), None);
    }
}
