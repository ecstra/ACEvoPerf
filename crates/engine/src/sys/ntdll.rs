//! The entries of `ntdll.dll` the log's header reads, looked up by name at
//! run time since two of them exist only under Wine, and what Windows says
//! of a thread.

use core::ffi::c_char;

pub use windows_sys::Wdk::System::Threading::{NtQueryInformationThread, ThreadBasicInformation};
pub use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;

/// What `NtQueryInformationThread` answers for `ThreadBasicInformation`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ThreadBasics {
    pub exit_status: i32,
    /// Where the thread's own block lies, its `TEB`.
    pub block: usize,
    pub process: usize,
    pub thread: usize,
    pub affinity: usize,
    pub priority: i32,
    pub base_priority: i32,
}

/// In a thread's block, the highest address of the stack it runs on, and the
/// lowest one that is set aside for it. A fiber's are there while it runs.
pub const BLOCK_STACK_HIGH: usize = 0x08;
pub const BLOCK_STACK_LOW: usize = 0x1478;

/// In a thread's block, the lowest address its stack has grown to. The page
/// below it is the one Windows guards, whose first touch makes the stack grow
/// where its own thread does it and is an exception where another one does.
pub const BLOCK_STACK_USED: usize = 0x10;

/// `RtlGetVersion`, which reports Windows' real version where
/// `GetVersionEx` reports the one the exe's manifest asks for.
pub type RtlGetVersion = unsafe extern "system" fn(info: *mut OSVERSIONINFOW) -> i32;

/// Wine's `wine_get_version`, a NUL ended version such as `9.0`.
pub type WineGetVersion = unsafe extern "C" fn() -> *const c_char;

/// Wine's `wine_get_host_version`, the host's system name such as `Linux`
/// and its release, each a NUL ended string Wine keeps.
pub type WineGetHostVersion =
    unsafe extern "C" fn(sysname: *mut *const c_char, release: *mut *const c_char);
