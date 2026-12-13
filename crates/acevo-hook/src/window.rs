//! The game's windows, as Windows sees them.

use std::ptr;

use acevo_sys::win32::{
    BOOL, EnumWindows, GetCurrentProcessId, GetWindowThreadProcessId, HWND, IsHungAppWindow, LPARAM,
};

use crate::guard::guard;
use crate::process;

/// Whether a top level window of the process's thread named `thread` reads
/// as hung, which Windows says of a window whose thread has not looked at
/// its messages for 5 s. `None` where that thread has no window.
pub fn thread_window_hung(thread: &str) -> Option<bool> {
    let mut windows: Vec<HWND> = Vec::new();
    let list = (&raw mut windows).expose_provenance().cast_signed();
    // SAFETY: the callback runs during the call, on this thread, and only pushes to the vector the parameter points at, which outlives the call.
    unsafe { EnumWindows(Some(collect), list) };
    // SAFETY: GetCurrentProcessId takes nothing and only reads the process's id.
    let own = unsafe { GetCurrentProcessId() };
    let mut answer = None;
    for window in windows {
        let mut owner = 0;
        // SAFETY: a plain query on a window handle, which answers 0 for one that has gone.
        let thread_id = unsafe { GetWindowThreadProcessId(window, &raw mut owner) };
        if owner != own
            || thread_id == 0
            || process::thread_name(thread_id).as_deref() != Some(thread)
        {
            continue;
        }
        // SAFETY: a plain query on a window handle.
        let hung = unsafe { IsHungAppWindow(window) } != 0;
        answer = Some(answer.unwrap_or(false) || hung);
    }
    answer
}

/// Adds each top level window to the list `thread_window_hung` passed.
unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    guard(1, || {
        let windows = ptr::with_exposed_provenance_mut::<Vec<HWND>>(list.cast_unsigned());
        // SAFETY: EnumWindows hands back the pointer thread_window_hung gave it, to a vector alive and not otherwise borrowed for the call.
        if let Some(windows) = unsafe { windows.as_mut() } {
            windows.push(window);
        }
        1
    })
}
