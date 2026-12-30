//! The memory of the processor's side the game takes itself. Its calls of
//! `malloc` and the like go to mimalloc, an allocator made for many threads,
//! and no longer to Windows' heap, which has one lock for all of them. A
//! piece always goes back to the one it came from, which mimalloc tells by
//! its address. The game shares the C runtime with the libraries beside it,
//! so theirs ask the same before they give a piece back.

#![expect(
    unsafe_code,
    reason = "the hook this fix has in the game, and the functions of the game behind it"
)]

pub mod give_back;

use std::collections::BTreeMap;
use std::ffi::{CStr, c_void};
use std::mem::transmute;
use std::ptr;
use std::sync::{Mutex, OnceLock, TryLockError};

use base::game_build::Version;
use engine::guard::guard;
use engine::import_calls::{Import, ImportError, exported};
use engine::patch::Image;
use engine::process::{Loaded, module_at, modules};
use engine::sys::win32::RtlCaptureStackBackTrace;
use libmimalloc_sys as mimalloc;

const CRT_HEAP: &str = "api-ms-win-crt-heap-l1-1-0.dll";

/// The names the C runtime's functions for memory are imported by.
const CRT: [&str; 2] = [CRT_HEAP, "ucrtbase.dll"];

/// The libraries of Windows' own the game's C++ code hands pieces to, beside
/// those in its folder.
const RUNTIMES: [&str; 3] = ["msvcp140", "vcruntime140", "concrt140"];

/// How many places in libraries that gave back a piece of the game's are
/// kept apart.
const MOST_PLACES: usize = 64;

type Malloc = unsafe extern "C" fn(bytes: usize) -> *mut c_void;
type Calloc = unsafe extern "C" fn(count: usize, bytes: usize) -> *mut c_void;
type Realloc = unsafe extern "C" fn(piece: *mut c_void, bytes: usize) -> *mut c_void;
type Recalloc = unsafe extern "C" fn(piece: *mut c_void, count: usize, bytes: usize) -> *mut c_void;
type Free = unsafe extern "C" fn(piece: *mut c_void);
type Size = unsafe extern "C" fn(piece: *mut c_void) -> usize;

/// Why the game's memory stays Windows'.
#[derive(Debug, thiserror::Error)]
pub enum GameMemoryError {
    #[error("the game's exe could not be found")]
    NoImage,
    #[error("the game build is not one the mod knows")]
    UnknownBuild,
    #[error("the game does not take its memory from the C runtime")]
    NotImported,
    #[error("the game's calls for memory are already looked after")]
    AlreadyTaken,
    #[error(transparent)]
    Import(#[from] ImportError),
}

/// The C runtime's own functions, for the pieces that are its own.
#[derive(Clone, Copy)]
struct Runtime {
    free: Free,
    realloc: Realloc,
    recalloc: Recalloc,
    size: Size,
}

/// Set before any call comes to the mod.
static RUNTIME: OnceLock<Runtime> = OnceLock::new();

/// Where a library gave back a piece of the game's, and how often.
static PLACES: Mutex<BTreeMap<usize, u64>> = Mutex::new(BTreeMap::new());

/// The libraries whose calls ask first, by where they lie.
static WATCHED: Mutex<Vec<usize>> = Mutex::new(Vec::new());

/// Has the game's own calls for memory go to mimalloc, where the build is one
/// the mod knows. Answers how many libraries ask first from now on.
pub fn install() -> Result<usize, GameMemoryError> {
    let image = Image::main().ok_or(GameMemoryError::NoImage)?;
    if image.stamp().and_then(Version::of).is_none() {
        return Err(GameMemoryError::UnknownBuild);
    }
    take_over(image)
}

fn take_over(image: Image) -> Result<usize, GameMemoryError> {
    let find = |function: &'static CStr| {
        Import::find(image, CRT_HEAP, function)?.ok_or(GameMemoryError::NotImported)
    };
    // all are found before the first is pointed, so it is all of them or none
    let [take, take_empty, grow, grow_empty, give] =
        [c"malloc", c"calloc", c"realloc", c"_recalloc", c"free"].map(find);
    let (take, take_empty, grow, grow_empty, give) =
        (take?, take_empty?, grow?, grow_empty?, give?);
    let size = exported(CRT_HEAP, c"_msize").ok_or(GameMemoryError::NotImported)?;
    let runtime = Runtime {
        // SAFETY: the C runtime exports this address as free, which has this shape.
        free: unsafe { transmute::<*mut c_void, Free>(give.held()) },
        // SAFETY: the C runtime exports this address as realloc, which has this shape.
        realloc: unsafe { transmute::<*mut c_void, Realloc>(grow.held()) },
        // SAFETY: the C runtime exports this address as _recalloc, which has this shape.
        recalloc: unsafe { transmute::<*mut c_void, Recalloc>(grow_empty.held()) },
        // SAFETY: the C runtime exports this address as _msize, which has this shape.
        size: unsafe { transmute::<*mut c_void, Size>(size) },
    };
    if RUNTIME.set(runtime).is_err() {
        return Err(GameMemoryError::AlreadyTaken);
    }
    // whoever may give a piece back has to ask before the first one is made
    let libraries = watch_libraries();
    give.point((game::free as Free) as *mut c_void)?;
    grow.point((game::realloc as Realloc) as *mut c_void)?;
    grow_empty.point((game::recalloc as Recalloc) as *mut c_void)?;
    take.point((game::malloc as Malloc) as *mut c_void)?;
    take_empty.point((game::calloc as Calloc) as *mut c_void)?;
    Ok(libraries)
}

/// Has the libraries that were not there before ask first too. Answers how
/// many of them there are.
pub fn watch_libraries() -> usize {
    let mut watched = match WATCHED.try_lock() {
        Ok(watched) => watched,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return 0,
    };
    let loaded = modules();
    let own = module_at((watch_libraries as fn() -> usize) as usize).map(|own| own.base);
    let new = not_watched(&loaded, own, &watched);
    watched.extend(new.iter().map(|library| library.base));
    new.into_iter().filter(|library| ask_first(library)).count()
}

/// The libraries the game may hand its pieces to, of those loaded, the exe
/// first, but for the mod's own and those `watched` already.
fn not_watched<'a>(loaded: &'a [Loaded], own: Option<usize>, watched: &[usize]) -> Vec<&'a Loaded> {
    let Some((exe, others)) = loaded.split_first() else {
        return Vec::new();
    };
    let folder = exe.folder().to_lowercase();
    others
        .iter()
        .filter(|library| Some(library.base) != own)
        .filter(|library| !watched.contains(&library.base))
        .filter(|library| is_the_game_s(library, &folder))
        .collect()
}

/// Whether the game's own code may hand its pieces to a library.
fn is_the_game_s(library: &Loaded, folder: &str) -> bool {
    let name = library.name().to_lowercase();
    library.path.to_lowercase().starts_with(folder)
        || RUNTIMES.iter().any(|runtime| name.starts_with(runtime))
}

/// Puts the question in front of a library's own calls. Answers whether it
/// has any.
fn ask_first(library: &Loaded) -> bool {
    let image = Image::of(library);
    let calls: [(&'static CStr, *mut c_void); 4] = [
        (c"free", (library::free as Free) as *mut c_void),
        (c"realloc", (library::realloc as Realloc) as *mut c_void),
        (c"_recalloc", (library::recalloc as Recalloc) as *mut c_void),
        (c"_msize", (library::size as Size) as *mut c_void),
    ];
    let mut asks = false;
    for dll in CRT {
        for (function, ours) in calls {
            // one that goes elsewhere is somebody else's, and gives back what it knows
            if let Ok(Some(import)) = Import::find(image, dll, function) {
                asks |= import.point(ours).is_ok();
            }
        }
    }
    asks
}

/// The libraries that gave back pieces of the game's, and how often each.
pub fn given_back_by_libraries() -> Vec<(String, u64)> {
    let places = match PLACES.try_lock() {
        Ok(places) => places.clone(),
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner().clone(),
        Err(TryLockError::WouldBlock) => return Vec::new(),
    };
    let mut libraries: BTreeMap<String, u64> = BTreeMap::new();
    for (place, times) in places {
        let name = module_at(place).map_or_else(|| "a library that is gone".to_owned(), |m| m.name);
        *libraries.entry(name).or_default() += times;
    }
    libraries.into_iter().collect()
}

/// A library has a piece of the game's in its hands. Notes where, beside the
/// call itself.
#[inline(never)]
fn note() {
    let mut caller = ptr::null_mut();
    // SAFETY: the call writes one address into the place it is given, and the hash is optional. It leaves out this function and the one the library called.
    let found = unsafe { RtlCaptureStackBackTrace(2, 1, &raw mut caller, ptr::null_mut()) };
    if found == 0 {
        return;
    }
    guard((), || {
        if let Ok(mut places) = PLACES.try_lock() {
            count(&mut places, caller.addr());
        }
    });
}

/// One more for a place, where it is among the first ones.
fn count(places: &mut BTreeMap<usize, u64>, place: usize) {
    if places.len() < MOST_PLACES || places.contains_key(&place) {
        *places.entry(place).or_default() += 1;
    }
}

/// Whether a piece came from mimalloc.
fn is_ours(piece: *mut c_void) -> bool {
    // SAFETY: mimalloc looks the address up in its own table and reads nothing there.
    unsafe { mimalloc::mi_any_heap_contains(piece) }
}

/// What the exe calls. These only choose between two allocators and hold no
/// code of the mod's that could panic.
mod game {
    use super::{RUNTIME, c_void, is_ours, mimalloc, ptr};

    pub(super) unsafe extern "C" fn malloc(bytes: usize) -> *mut c_void {
        // SAFETY: mimalloc takes any size.
        unsafe { mimalloc::mi_malloc(bytes) }
    }

    pub(super) unsafe extern "C" fn calloc(count: usize, bytes: usize) -> *mut c_void {
        // SAFETY: mimalloc takes any count and size, and checks what they come to.
        unsafe { mimalloc::mi_calloc(count, bytes) }
    }

    pub(super) unsafe extern "C" fn realloc(piece: *mut c_void, bytes: usize) -> *mut c_void {
        if piece.is_null() {
            // SAFETY: mimalloc takes any size.
            return unsafe { mimalloc::mi_malloc(bytes) };
        }
        if !is_ours(piece) {
            let Some(runtime) = RUNTIME.get() else {
                return ptr::null_mut();
            };
            // SAFETY: the C runtime made the piece, and its own function takes it as the game gave it.
            return unsafe { (runtime.realloc)(piece, bytes) };
        }
        if bytes == 0 {
            // the C runtime gives the piece back then and answers none
            // SAFETY: mimalloc made the piece, and the game is done with it.
            unsafe { mimalloc::mi_free(piece) };
            return ptr::null_mut();
        }
        // SAFETY: mimalloc made the piece.
        unsafe { mimalloc::mi_realloc(piece, bytes) }
    }

    pub(super) unsafe extern "C" fn recalloc(
        piece: *mut c_void,
        count: usize,
        bytes: usize,
    ) -> *mut c_void {
        if piece.is_null() {
            // SAFETY: mimalloc takes any count and size, and checks what they come to.
            return unsafe { mimalloc::mi_calloc(count, bytes) };
        }
        if !is_ours(piece) {
            let Some(runtime) = RUNTIME.get() else {
                return ptr::null_mut();
            };
            // SAFETY: the C runtime made the piece, and its own function takes it as the game gave it.
            return unsafe { (runtime.recalloc)(piece, count, bytes) };
        }
        let Some(wanted) = count.checked_mul(bytes) else {
            return ptr::null_mut();
        };
        if wanted == 0 {
            // SAFETY: mimalloc made the piece, and the game is done with it.
            unsafe { mimalloc::mi_free(piece) };
            return ptr::null_mut();
        }
        // SAFETY: mimalloc made the piece.
        let held = unsafe { mimalloc::mi_usable_size(piece) };
        // it was made empty to its very end, so all behind what the game wrote is empty still
        // SAFETY: mimalloc made the piece, which has so many bytes.
        unsafe { mimalloc::mi_rezalloc(piece, held, wanted) }
    }

    pub(super) unsafe extern "C" fn free(piece: *mut c_void) {
        if piece.is_null() {
            return;
        }
        if is_ours(piece) {
            // SAFETY: mimalloc made the piece, and the game is done with it.
            unsafe { mimalloc::mi_free(piece) }
        } else if let Some(runtime) = RUNTIME.get() {
            // SAFETY: the C runtime made the piece, and the game is done with it.
            unsafe { (runtime.free)(piece) }
        }
    }
}

/// What the libraries beside the exe call. Their own pieces stay the C
/// runtime's.
mod library {
    use super::{RUNTIME, c_void, game, is_ours, mimalloc, note, ptr};

    pub(super) unsafe extern "C" fn free(piece: *mut c_void) {
        if !piece.is_null() && is_ours(piece) {
            note();
        }
        // SAFETY: as the library called it.
        unsafe { game::free(piece) }
    }

    pub(super) unsafe extern "C" fn realloc(piece: *mut c_void, bytes: usize) -> *mut c_void {
        if !piece.is_null() && is_ours(piece) {
            note();
            // SAFETY: as the library called it.
            return unsafe { game::realloc(piece, bytes) };
        }
        let Some(runtime) = RUNTIME.get() else {
            return ptr::null_mut();
        };
        // SAFETY: a piece of the C runtime's or none, as the library called it.
        unsafe { (runtime.realloc)(piece, bytes) }
    }

    pub(super) unsafe extern "C" fn recalloc(
        piece: *mut c_void,
        count: usize,
        bytes: usize,
    ) -> *mut c_void {
        if !piece.is_null() && is_ours(piece) {
            note();
            // SAFETY: as the library called it.
            return unsafe { game::recalloc(piece, count, bytes) };
        }
        let Some(runtime) = RUNTIME.get() else {
            return ptr::null_mut();
        };
        // SAFETY: a piece of the C runtime's or none, as the library called it.
        unsafe { (runtime.recalloc)(piece, count, bytes) }
    }

    pub(super) unsafe extern "C" fn size(piece: *mut c_void) -> usize {
        if !piece.is_null() && is_ours(piece) {
            note();
            // SAFETY: mimalloc made the piece, and the library still has it.
            return unsafe { mimalloc::mi_usable_size(piece) };
        }
        let Some(runtime) = RUNTIME.get() else {
            return usize::MAX;
        };
        // SAFETY: a piece of the C runtime's or none, as the library called it.
        unsafe { (runtime.size)(piece) }
    }
}

#[cfg(test)]
mod tests {
    use std::hint::black_box;
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    // the test's own exe imports them, as the game's does
    unsafe extern "C" {
        #[link_name = "malloc"]
        fn imported_malloc(bytes: usize) -> *mut c_void;
        #[link_name = "calloc"]
        fn imported_calloc(count: usize, bytes: usize) -> *mut c_void;
        #[link_name = "realloc"]
        fn imported_realloc(piece: *mut c_void, bytes: usize) -> *mut c_void;
        #[link_name = "_recalloc"]
        fn imported_recalloc(piece: *mut c_void, count: usize, bytes: usize) -> *mut c_void;
        #[link_name = "free"]
        fn imported_free(piece: *mut c_void);
    }

    /// The test's exe, whose calls go to mimalloc from the first test on, and
    /// a piece it took before.
    fn early_piece() -> usize {
        static EARLY: OnceLock<usize> = OnceLock::new();
        *EARLY.get_or_init(|| {
            // SAFETY: malloc takes any size.
            let early = black_box(unsafe { imported_malloc(black_box(100)) });
            fill(early, 100);
            let watched = take_over(Image::main().unwrap()).unwrap();
            ASK_FIRST.set(watched).unwrap();
            early.expose_provenance()
        })
    }

    /// How many libraries asked first right after that.
    static ASK_FIRST: OnceLock<usize> = OnceLock::new();

    #[test]
    fn the_c_runtime_s_libraries_ask_first_and_windows_own_do_not() {
        early_piece();
        let loaded = modules();
        let (exe, others) = loaded.split_first().unwrap();
        let folder = exe.folder().to_lowercase();
        let mut asking = 0;
        for library in others {
            let image = Image::of(library);
            let goes_to = |function| Import::find(image, CRT_HEAP, function);
            for function in [c"free", c"realloc"] {
                match goes_to(function) {
                    // it goes to the mod's and no longer to the C runtime's
                    Err(_) => assert!(is_the_game_s(library, &folder), "{library:?}"),
                    Ok(Some(_)) => assert!(!is_the_game_s(library, &folder), "{library:?}"),
                    Ok(None) => {}
                }
            }
            asking += usize::from(goes_to(c"free").is_err());
        }
        assert!(asking > 0);
        assert_eq!(ASK_FIRST.get(), Some(&asking));
        // the same ones are not counted again
        assert_eq!(watch_libraries(), 0);
        assert!(matches!(
            take_over(Image::main().unwrap()),
            Err(GameMemoryError::Import(ImportError::SlotDiffers(_)))
        ));
    }

    #[test]
    fn a_library_without_such_calls_is_not_counted() {
        let loaded = modules();
        let mut windows = loaded.iter().filter(|library| {
            let name = library.name().to_lowercase();
            name == "ntdll.dll" || name == "kernel32.dll"
        });
        assert!(windows.all(|library| !ask_first(library)));
    }

    #[test]
    fn only_so_many_places_are_kept_apart() {
        let mut places = BTreeMap::new();
        for place in 0..MOST_PLACES + 5 {
            count(&mut places, place);
        }
        count(&mut places, 3);
        assert_eq!(places.len(), MOST_PLACES);
        assert_eq!(places[&3], 2);
        assert_eq!(places.get(&MOST_PLACES), None);
    }

    fn piece(bytes: usize) -> *mut c_void {
        early_piece();
        // SAFETY: malloc takes any size.
        black_box(unsafe { imported_malloc(black_box(bytes)) })
    }

    fn fill(piece: *mut c_void, bytes: usize) {
        // SAFETY: the piece has room for so many bytes.
        unsafe { piece.cast::<u8>().write_bytes(0xA5, bytes) };
    }

    fn holds(piece: *mut c_void, bytes: usize, wanted: u8) -> bool {
        // SAFETY: the piece has so many bytes, all of them written.
        let held = unsafe { std::slice::from_raw_parts(piece.cast::<u8>(), bytes) };
        held.iter().all(|&byte| byte == wanted)
    }

    fn give(piece: *mut c_void) {
        // SAFETY: the tests give back what they took, once.
        unsafe { imported_free(black_box(piece)) }
    }

    #[test]
    fn an_exe_nobody_knows_keeps_its_own_memory() {
        assert!(matches!(install(), Err(GameMemoryError::UnknownBuild)));
    }

    #[test]
    fn what_the_exe_takes_comes_from_mimalloc_and_goes_back_to_it() {
        for bytes in [0, 1, 16, 100, 4_096, 65_536, 1_000_000, 50_000_000] {
            let piece = piece(bytes);
            assert!(is_ours(piece), "{bytes}");
            assert_eq!(piece.addr() % if bytes > 8 { 16 } else { 8 }, 0);
            fill(piece, bytes);
            give(piece);
        }
        give(ptr::null_mut());
        // SAFETY: calloc takes any count and size.
        let empty = unsafe { imported_calloc(300, 7) };
        assert!(is_ours(empty) && holds(empty, 2_100, 0));
        give(empty);
        // SAFETY: a count and a size that no memory has room for.
        let none = black_box(unsafe { imported_calloc(black_box(usize::MAX / 2), 4) });
        assert!(none.is_null());
    }

    #[test]
    fn a_piece_of_the_c_runtime_s_goes_back_there() {
        let early = ptr::with_exposed_provenance_mut(early_piece());
        assert!(!is_ours(early));
        // SAFETY: the test took the piece before, and nobody else grows it.
        let grown = unsafe { imported_realloc(early, 50_000) };
        assert!(!is_ours(grown) && holds(grown, 100, 0xA5));
        give(grown);
    }

    #[test]
    fn a_piece_grows_and_shrinks_as_the_c_runtime_has_it() {
        let small = piece(100);
        fill(small, 100);
        // SAFETY: the piece is the test's own, as are those the calls below answer.
        let large = unsafe { imported_realloc(small, 300_000) };
        assert!(is_ours(large) && holds(large, 100, 0xA5));
        // SAFETY: as above.
        let less = unsafe { imported_realloc(large, 50) };
        assert!(holds(less, 50, 0xA5));
        // SAFETY: as above. No bytes give the piece back.
        assert!(unsafe { imported_realloc(less, 0) }.is_null());
        // SAFETY: no piece at all asks for a new one.
        let new = unsafe { imported_realloc(ptr::null_mut(), 40) };
        assert!(is_ours(new));
        give(new);
        // SAFETY: no piece at all asks for a new one.
        let empty = unsafe { imported_recalloc(ptr::null_mut(), 10, 10) };
        assert!(is_ours(empty) && holds(empty, 100, 0));
        // SAFETY: the piece is the test's own.
        let more = unsafe { imported_recalloc(empty, 1_000, 10) };
        assert!(holds(more, 10_000, 0));
        give(more);
    }

    #[test]
    fn a_library_s_calls_know_both_kinds() {
        let runtime = {
            early_piece();
            *RUNTIME.get().unwrap()
        };
        let made_by = |dll: &str| {
            let malloc = exported(dll, c"malloc").unwrap();
            // SAFETY: the C runtime exports this address as malloc, which has this shape.
            let malloc = unsafe { transmute::<*mut c_void, Malloc>(malloc) };
            // SAFETY: malloc takes any size.
            unsafe { malloc(200) }
        };
        let (own, game_s) = (made_by(CRT_HEAP), piece(200));
        assert!(!is_ours(own) && is_ours(game_s));
        fill(own, 200);
        fill(game_s, 200);
        // SAFETY: both pieces are the test's own until they are given back below.
        let sizes = [own, game_s].map(|piece| unsafe { library::size(piece) });
        // SAFETY: the C runtime made this one.
        assert_eq!(sizes[0], unsafe { (runtime.size)(own) });
        assert!(sizes[1] >= 200);
        for piece in [own, game_s] {
            let is_the_game_s = is_ours(piece);
            // SAFETY: as above.
            let grown = unsafe { library::realloc(piece, 70_000) };
            assert_eq!(is_ours(grown), is_the_game_s);
            assert!(holds(grown, 200, 0xA5));
            // SAFETY: as above.
            unsafe { library::free(grown) };
        }
        // SAFETY: no piece at all, which a library's calls take from the C runtime.
        let new = unsafe { library::realloc(ptr::null_mut(), 10) };
        assert!(!is_ours(new));
        // SAFETY: as above.
        let empty = unsafe { library::recalloc(ptr::null_mut(), 10, 10) };
        assert!(!is_ours(empty) && holds(empty, 100, 0));
        // SAFETY: the piece is the test's own.
        let longer = unsafe { library::recalloc(empty, 20, 10) };
        assert!(holds(longer, 200, 0));
        for piece in [new, longer, ptr::null_mut()] {
            // SAFETY: both are the test's own, and none at all is taken too.
            unsafe { library::free(piece) };
        }
        let noted = given_back_by_libraries();
        assert_eq!(noted.len(), 1, "{noted:?}");
        assert!(noted[0].0.starts_with("loading"), "{noted:?}");
        assert!(noted[0].1 >= 3, "{noted:?}");
    }

    #[test]
    fn pieces_taken_by_one_thread_are_given_back_by_another() {
        early_piece();
        let threads = 6;
        let (hands, takes): (Vec<_>, Vec<_>) = (0..threads)
            .map(|_| mpsc::channel::<(usize, usize)>())
            .unzip();
        let running: Vec<_> = takes
            .into_iter()
            .enumerate()
            .map(|(number, takes)| {
                let next = hands[(number + 1) % threads].clone();
                thread::spawn(move || {
                    let mut given = 0;
                    for turn in 0..20_000_usize {
                        let bytes = 8 + turn * 37 % 3_000;
                        let own = piece(bytes);
                        fill(own, bytes);
                        next.send((own.expose_provenance(), bytes)).unwrap();
                        for (address, bytes) in takes.try_iter() {
                            let other = ptr::with_exposed_provenance_mut(address);
                            assert!(holds(other, bytes, 0xA5));
                            give(other);
                            given += 1;
                        }
                    }
                    drop(next);
                    for (address, _) in takes {
                        give(ptr::with_exposed_provenance_mut(address));
                        given += 1;
                    }
                    given
                })
            })
            .collect();
        drop(hands);
        let given: usize = running.into_iter().map(|run| run.join().unwrap()).sum();
        assert_eq!(given, threads * 20_000);
    }

    #[test]
    fn the_exe_the_mod_and_those_watched_already_are_left_out() {
        let loaded: Vec<Loaded> = [
            r"D:\ACE\AssettoCorsaEVO.exe",
            r"D:\ACE\dstorage.dll",
            r"D:\ACE\cohtml.dll",
            r"C:\Windows\System32\d3d12.dll",
            r"C:\Windows\System32\msvcp140.dll",
        ]
        .into_iter()
        .zip(1..)
        .map(|(path, base)| Loaded {
            path: path.to_owned(),
            base,
        })
        .collect();
        let bases = |own, watched: &[usize]| {
            let new = not_watched(&loaded, own, watched);
            new.iter().map(|library| library.base).collect::<Vec<_>>()
        };
        assert_eq!(bases(Some(2), &[]), [3, 5]);
        assert_eq!(bases(Some(2), &[3]), [5]);
        assert_eq!(bases(Some(2), &[5, 3]), []);
        assert_eq!(bases(None, &[]), [2, 3, 5]);
        assert_eq!(not_watched(&[], None, &[]), Vec::<&Loaded>::new());
    }

    #[test]
    fn the_game_s_own_libraries_and_the_c_runtime_s_are_watched() {
        let library = |path: &str| Loaded {
            path: path.to_owned(),
            base: 0,
        };
        for (path, wanted) in [
            (r"D:\Games\ACE\cohtml.dll", true),
            (r"d:\games\ace\plugins\sl.common.dll", true),
            (r"C:\Windows\System32\MSVCP140.dll", true),
            (r"C:\Windows\System32\VCRUNTIME140_1.dll", true),
            (r"C:\Windows\System32\d3d12.dll", false),
            (r"D:\Games\ACE2\other.dll", false),
        ] {
            assert_eq!(
                is_the_game_s(&library(path), r"d:\games\ace\"),
                wanted,
                "{path}"
            );
        }
    }
}
