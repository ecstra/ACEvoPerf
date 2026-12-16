//! Catches the game's exit calls, so the mod's log can end with its
//! summary. The game ends itself with `TerminateProcess` or the C runtime's
//! `exit` rather than closing its window first, so these calls are the last
//! clean moment a DLL gets outside `DllMain`. Each hook points one slot of
//! the exe's import table at the mod's function, which runs the summary once
//! and hands the call on to the address the slot held. It only calls into
//! Windows and the game, so a launch of the game proves it, not a unit test.

use std::ffi::{CStr, c_void};
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use acevo_core::game_build::known_build;
use acevo_sys::win32::{
    BOOL, GetCurrentProcess, GetCurrentProcessId, GetModuleHandleW, GetProcAddress, GetProcessId,
    HANDLE, PAGE_READWRITE, VirtualProtect,
};

use crate::guard::guard;
use crate::imports::import_slot;
use crate::patch::Image;
use crate::process;

const KERNEL32: &str = "KERNEL32.dll";
const CRT_RUNTIME: &str = "api-ms-win-crt-runtime-l1-1-0.dll";

/// Why the exit calls were not caught.
#[derive(Debug, thiserror::Error)]
pub enum ExitHookError {
    #[error("the game's exe could not be found")]
    NoImage,
    #[error("the game build is not one the mod knows")]
    UnknownBuild,
    #[error("the exit calls are already caught")]
    AlreadyCaught,
    #[error("the game's exe imports none of the exit calls")]
    NoExitCall,
    #[error("the import slot for {0} holds another address than the function")]
    SlotDiffers(&'static str),
    #[error("Windows refused to make the import slot for {0} writable")]
    Protect(&'static str),
    #[error("the import slot for {0} could not be written")]
    Write(&'static str),
}

/// What runs once as the game exits.
static ON_EXIT: OnceLock<fn()> = OnceLock::new();

/// Whether it has run, so a second exit call does not run it again.
static RAN: AtomicBool = AtomicBool::new(false);

/// The addresses each slot held before it was hooked.
static TERMINATE_PROCESS: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static EXIT_PROCESS: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static EXIT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static UNDERSCORE_EXIT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static QUICK_EXIT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

type TerminateProcess = unsafe extern "system" fn(HANDLE, u32) -> BOOL;
type ExitProcess = unsafe extern "system" fn(u32) -> !;
type Exit = unsafe extern "C" fn(i32) -> !;

/// One exit call the exe may import, and the hook that takes its place.
struct Hook {
    dll: &'static str,
    function: &'static CStr,
    replacement: *mut c_void,
    original: &'static AtomicPtr<c_void>,
}

/// Points the exe's exit imports at the mod's hooks, which run `on_exit`
/// once before the game's own call, and answers the calls it caught.
pub fn install(on_exit: fn()) -> Result<Vec<&'static str>, ExitHookError> {
    let image = Image::main().ok_or(ExitHookError::NoImage)?;
    if image.stamp().and_then(known_build).is_none() {
        return Err(ExitHookError::UnknownBuild);
    }
    if ON_EXIT.set(on_exit).is_err() {
        return Err(ExitHookError::AlreadyCaught);
    }
    let hooks = [
        Hook {
            dll: KERNEL32,
            function: c"TerminateProcess",
            replacement: (terminate_process as TerminateProcess) as *mut c_void,
            original: &TERMINATE_PROCESS,
        },
        Hook {
            dll: KERNEL32,
            function: c"ExitProcess",
            replacement: (exit_process as ExitProcess) as *mut c_void,
            original: &EXIT_PROCESS,
        },
        Hook {
            dll: CRT_RUNTIME,
            function: c"exit",
            replacement: (exit as Exit) as *mut c_void,
            original: &EXIT,
        },
        Hook {
            dll: CRT_RUNTIME,
            function: c"_exit",
            replacement: (underscore_exit as Exit) as *mut c_void,
            original: &UNDERSCORE_EXIT,
        },
        Hook {
            dll: CRT_RUNTIME,
            function: c"quick_exit",
            replacement: (quick_exit as Exit) as *mut c_void,
            original: &QUICK_EXIT,
        },
    ];
    let read = |rva: u32, len: usize| {
        let mut bytes = vec![0; len];
        image
            .address(usize::try_from(rva).ok()?)
            .filter(|&address| process::read_memory(address, &mut bytes))
            .map(|_| bytes)
    };
    let mut caught = Vec::new();
    for hook in &hooks {
        let name = hook.function.to_str().unwrap_or_default();
        let Some(slot) = import_slot(&read, hook.dll, name) else {
            continue;
        };
        let address = usize::try_from(slot)
            .ok()
            .and_then(|slot| image.address(slot))
            .ok_or(ExitHookError::SlotDiffers(name))?;
        point(address, hook, name)?;
        caught.push(name);
    }
    if caught.is_empty() {
        Err(ExitHookError::NoExitCall)
    } else {
        Ok(caught)
    }
}

/// Points the slot at `address` at the hook, after checking it holds the
/// function the DLL exports under that name.
fn point(address: usize, hook: &Hook, name: &'static str) -> Result<(), ExitHookError> {
    let expected = exported(hook.dll, hook.function).ok_or(ExitHookError::SlotDiffers(name))?;
    let mut held = [0; size_of::<usize>()];
    if !process::read_memory(address, &mut held) || usize::from_le_bytes(held) != expected.addr() {
        return Err(ExitHookError::SlotDiffers(name));
    }
    hook.original.store(expected, Ordering::Release);
    let mut old = 0;
    // SAFETY: the eight bytes are the exe's import slot checked above, inside its loaded image.
    let writable = unsafe {
        VirtualProtect(
            ptr::without_provenance(address),
            size_of::<usize>(),
            PAGE_READWRITE,
            &raw mut old,
        )
    };
    if writable == 0 {
        return Err(ExitHookError::Protect(name));
    }
    let written = process::write_memory(address, &hook.replacement.addr().to_le_bytes());
    let mut ignored = 0;
    // SAFETY: puts back the protection read above on the same eight bytes. Where it fails the slot stays writable, which changes nothing it does.
    unsafe {
        VirtualProtect(
            ptr::without_provenance(address),
            size_of::<usize>(),
            old,
            &raw mut ignored,
        )
    };
    if written {
        Ok(())
    } else {
        Err(ExitHookError::Write(name))
    }
}

/// The address `dll` exports `function` at, where the DLL is loaded.
fn exported(dll: &str, function: &CStr) -> Option<*mut c_void> {
    let wide: Vec<u16> = dll.encode_utf16().chain(Some(0)).collect();
    // SAFETY: the name is a NUL terminated wide string that outlives the call.
    let module = unsafe { GetModuleHandleW(wide.as_ptr()) };
    if module.is_null() {
        return None;
    }
    // SAFETY: the module is loaded, and the name is NUL terminated and outlives the call.
    let address = unsafe { GetProcAddress(module, function.as_ptr().cast()) }?;
    Some(address as *mut c_void)
}

/// Runs what waits for the exit, once, a panic in it caught.
fn run_on_exit() {
    if !RAN.swap(true, Ordering::AcqRel)
        && let Some(on_exit) = ON_EXIT.get()
    {
        guard((), on_exit);
    }
}

/// Whether `process` names this process, by its pseudo handle or its id.
fn is_this_process(process: HANDLE) -> bool {
    // SAFETY: GetCurrentProcess only hands back the pseudo handle for this process.
    if process == unsafe { GetCurrentProcess() } {
        return true;
    }
    // SAFETY: GetProcessId reads the id behind a handle and answers 0 for one it cannot read.
    let id = unsafe { GetProcessId(process) };
    // SAFETY: GetCurrentProcessId takes nothing and only reads the process's id.
    id != 0 && id == unsafe { GetCurrentProcessId() }
}

unsafe extern "system" fn terminate_process(process: HANDLE, code: u32) -> BOOL {
    if guard(false, || is_this_process(process)) {
        run_on_exit();
    }
    // SAFETY: the slot held kernel32's TerminateProcess, checked when it was hooked, and the hook runs only after that.
    let original = unsafe {
        std::mem::transmute::<*mut c_void, TerminateProcess>(
            TERMINATE_PROCESS.load(Ordering::Acquire),
        )
    };
    // SAFETY: the game's own arguments, handed on as they came.
    unsafe { original(process, code) }
}

unsafe extern "system" fn exit_process(code: u32) -> ! {
    run_on_exit();
    // SAFETY: the slot held kernel32's ExitProcess, checked when it was hooked.
    let original = unsafe {
        std::mem::transmute::<*mut c_void, ExitProcess>(EXIT_PROCESS.load(Ordering::Acquire))
    };
    // SAFETY: the game's own argument, handed on as it came.
    unsafe { original(code) }
}

unsafe extern "C" fn exit(code: i32) -> ! {
    run_on_exit();
    // SAFETY: the slot held the C runtime's exit, checked when it was hooked.
    let original =
        unsafe { std::mem::transmute::<*mut c_void, Exit>(EXIT.load(Ordering::Acquire)) };
    // SAFETY: the game's own argument, handed on as it came.
    unsafe { original(code) }
}

unsafe extern "C" fn underscore_exit(code: i32) -> ! {
    run_on_exit();
    // SAFETY: the slot held the C runtime's _exit, checked when it was hooked.
    let original = unsafe {
        std::mem::transmute::<*mut c_void, Exit>(UNDERSCORE_EXIT.load(Ordering::Acquire))
    };
    // SAFETY: the game's own argument, handed on as it came.
    unsafe { original(code) }
}

unsafe extern "C" fn quick_exit(code: i32) -> ! {
    run_on_exit();
    // SAFETY: the slot held the C runtime's quick_exit, checked when it was hooked.
    let original =
        unsafe { std::mem::transmute::<*mut c_void, Exit>(QUICK_EXIT.load(Ordering::Acquire)) };
    // SAFETY: the game's own argument, handed on as it came.
    unsafe { original(code) }
}
