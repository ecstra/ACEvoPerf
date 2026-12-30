//! Raw bindings to Windows, DirectStorage and Direct3D 12.
//!
//! Nothing here is safe to call on its own. The rest of the crate wraps it
//! in a safe API, and only code that hooks the game calls it from outside.

pub mod d3d12;
pub mod dstorage;
pub mod dxgi;
pub mod ntdll;

/// The parts of Microsoft's Win32 bindings the mod uses.
pub mod win32 {
    pub use windows_sys::Win32::Foundation::{
        CloseHandle, E_FAIL, FARPROC, FILETIME, GetLastError, HANDLE, HMODULE, HWND,
        INVALID_HANDLE_VALUE, LPARAM, LocalFree, STATUS_STACK_OVERFLOW, SYSTEMTIME, WAIT_OBJECT_0,
    };
    pub use windows_sys::Win32::System::Diagnostics::Debug::{
        AddVectoredExceptionHandler, CONTEXT, CONTEXT_FULL_AMD64, EXCEPTION_CONTINUE_SEARCH,
        EXCEPTION_POINTERS, FlushInstructionCache, GetThreadContext, IMAGE_RUNTIME_FUNCTION_ENTRY,
        MessageBeep, ReadProcessMemory, RtlAddFunctionTable, RtlCaptureStackBackTrace,
        RtlLookupFunctionEntry, RtlVirtualUnwind, WriteProcessMemory,
    };
    pub use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    pub use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW, GetProcAddress,
        LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    pub use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_DECOMMIT, MEM_FREE, MEM_IMAGE, MEM_RELEASE, MEM_RESERVE,
        MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_GUARD,
        PAGE_READWRITE, VirtualAlloc, VirtualProtect, VirtualQuery,
    };
    pub use windows_sys::Win32::System::Performance::{
        QueryPerformanceCounter, QueryPerformanceFrequency,
    };
    pub use windows_sys::Win32::System::ProcessStatus::{
        K32EnumProcessModules, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        PROCESS_MEMORY_COUNTERS_EX,
    };
    pub use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    pub use windows_sys::Win32::System::Threading::{
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CRITICAL_SECTION, CreateWaitableTimerExW,
        EnterCriticalSection, GetCurrentProcess, GetCurrentProcessId, GetCurrentThread,
        GetCurrentThreadId, GetProcessAffinityMask, GetProcessId, GetProcessIdOfThread,
        GetThreadDescription, GetThreadTimes, InitializeCriticalSection, LeaveCriticalSection,
        OpenThread, ResumeThread, SetThreadPriority, SetWaitableTimer, SuspendThread,
        THREAD_GET_CONTEXT, THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_LOWEST,
        THREAD_QUERY_INFORMATION, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
        TIMER_ALL_ACCESS, WaitForSingleObject,
    };
    pub use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_F6, VK_F7, VK_F8, VK_F9, VK_SHIFT,
    };
    #[cfg(test)]
    pub use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE, SendMessageW, WM_NULL,
    };
    pub use windows_sys::Win32::UI::WindowsAndMessaging::{
        DisableProcessWindowsGhosting, EnumWindows, GetForegroundWindow, GetWindowThreadProcessId,
        IsHungAppWindow, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MB_TOPMOST,
        MSG, MessageBoxW, PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW,
    };
    pub use windows_sys::core::{BOOL, GUID, HRESULT, PWSTR};
}
