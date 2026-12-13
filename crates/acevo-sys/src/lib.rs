//! Raw bindings to Windows, DirectStorage and the game's own structures.
//!
//! Nothing here is safe to call on its own. `acevo-hook` is the only crate
//! that depends on this one, and it wraps every binding in a safe API.

pub mod dstorage;

/// The parts of Microsoft's Win32 bindings the mod uses.
pub mod win32 {
    pub use windows_sys::Win32::Foundation::{E_FAIL, FARPROC, GetLastError, HMODULE, SYSTEMTIME};
    pub use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW};
    pub use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    pub use windows_sys::core::{GUID, HRESULT};
}
