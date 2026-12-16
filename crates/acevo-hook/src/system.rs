//! The system the game runs on, for the log's header: Windows' real version,
//! or under Wine, Wine's version and the host it runs on, told apart by the
//! exports Wine adds to `ntdll.dll` (DEC-006). It only calls into `ntdll`,
//! so the owner's launch proves it, not a unit test.

use std::ffi::CStr;
use std::ptr;

use acevo_core::header::System;
use acevo_sys::ntdll::{OSVERSIONINFOW, RtlGetVersion, WineGetHostVersion, WineGetVersion};
use acevo_sys::win32::{FARPROC, GetModuleHandleW, GetProcAddress};

/// Windows, or Wine and its host, as `ntdll.dll` reports them.
pub fn system() -> System {
    let name: Vec<u16> = "ntdll.dll".encode_utf16().chain(Some(0)).collect();
    // SAFETY: the name is a NUL terminated wide string that outlives the call, and ntdll is in every process.
    let ntdll = unsafe { GetModuleHandleW(name.as_ptr()) };
    if ntdll.is_null() {
        return System::Unknown;
    }
    // SAFETY: the module is loaded, and the name is NUL terminated and outlives the call.
    let wine_version: FARPROC =
        unsafe { GetProcAddress(ntdll, c"wine_get_version".as_ptr().cast()) };
    if let Some(wine_version) = wine_version {
        // SAFETY: Wine's ntdll declares wine_get_version as taking nothing and answering a C string.
        let wine_version = unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, WineGetVersion>(
                wine_version,
            )
        };
        // SAFETY: the module is loaded, and the name is NUL terminated and outlives the call.
        let host: FARPROC =
            unsafe { GetProcAddress(ntdll, c"wine_get_host_version".as_ptr().cast()) };
        return System::Wine {
            version: wine_text(wine_version),
            host: host.and_then(host_text),
        };
    }
    // SAFETY: the module is loaded, and the name is NUL terminated and outlives the call.
    let Some(get_version) = (unsafe { GetProcAddress(ntdll, c"RtlGetVersion".as_ptr().cast()) })
    else {
        return System::Unknown;
    };
    // SAFETY: ntdll declares RtlGetVersion as taking the version struct it fills.
    let get_version = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, RtlGetVersion>(get_version)
    };
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: u32::try_from(size_of::<OSVERSIONINFOW>()).unwrap_or_default(),
        ..OSVERSIONINFOW::default()
    };
    // SAFETY: the struct lives on this stack for the call, with its size filled in as RtlGetVersion asks.
    if unsafe { get_version(&raw mut info) } < 0 {
        return System::Unknown;
    }
    System::Windows {
        major: info.dwMajorVersion,
        minor: info.dwMinorVersion,
        build: info.dwBuildNumber,
    }
}

fn wine_text(wine_version: WineGetVersion) -> Option<String> {
    // SAFETY: wine_get_version answers a string Wine keeps for the life of the process.
    let text = unsafe { wine_version() };
    c_text(text)
}

/// The host's system and release, such as `Linux 6.12.1`.
fn host_text(host: unsafe extern "system" fn() -> isize) -> Option<String> {
    // SAFETY: Wine's ntdll declares wine_get_host_version as filling two C string pointers.
    let host = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, WineGetHostVersion>(host)
    };
    let mut system = ptr::null();
    let mut release = ptr::null();
    // SAFETY: both pointers live on this stack for the call, and Wine keeps the strings it points them at.
    unsafe { host(&raw mut system, &raw mut release) };
    match (c_text(system), c_text(release)) {
        (Some(system), Some(release)) => Some(format!("{system} {release}")),
        (Some(only), None) | (None, Some(only)) => Some(only),
        (None, None) => None,
    }
}

/// A C string Wine handed out, where the pointer is set.
fn c_text(text: *const std::ffi::c_char) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: Wine hands out NUL terminated strings it keeps for the life of the process.
    let text = unsafe { CStr::from_ptr(text) };
    Some(text.to_string_lossy().into_owned())
}
