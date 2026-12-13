//! Raw bindings to Windows, DirectStorage and the game's own structures.
//!
//! Nothing here is safe to call on its own. `acevo-hook` is the only crate
//! that depends on this one, and it wraps every binding in a safe API.

pub mod dstorage;
pub mod dxgi;

/// The parts of Microsoft's Win32 bindings the mod uses.
pub mod win32 {
    pub use windows_sys::Win32::Foundation::{E_FAIL, FARPROC, GetLastError, HMODULE, SYSTEMTIME};
    pub use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    pub use windows_sys::Win32::System::Performance::QueryPerformanceCounter;
    pub use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    pub use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    pub use windows_sys::Win32::System::Threading::GetCurrentProcess;
    pub use windows_sys::core::{GUID, HRESULT};
}
