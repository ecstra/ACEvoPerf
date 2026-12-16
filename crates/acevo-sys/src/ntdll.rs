//! The entries of `ntdll.dll` the log's header reads, looked up by name at
//! run time since two of them exist only under Wine.

use core::ffi::c_char;

pub use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;

/// `RtlGetVersion`, which reports Windows' real version where
/// `GetVersionEx` reports the one the exe's manifest asks for.
pub type RtlGetVersion = unsafe extern "system" fn(info: *mut OSVERSIONINFOW) -> i32;

/// Wine's `wine_get_version`, a NUL ended version such as `9.0`.
pub type WineGetVersion = unsafe extern "C" fn() -> *const c_char;

/// Wine's `wine_get_host_version`, the host's system name such as `Linux`
/// and its release, each a NUL ended string Wine keeps.
pub type WineGetHostVersion =
    unsafe extern "C" fn(sysname: *mut *const c_char, release: *mut *const c_char);
