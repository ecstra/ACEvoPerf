//! A Windows message box, which waits on the calling thread until the
//! player closes it, so only the mod's own threads ever call it. It only
//! calls into Windows, so a launch of the game proves it, not a unit test.

use std::ptr;

use crate::sys::win32::{
    DisableProcessWindowsGhosting, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MB_TOPMOST,
    MessageBoxW,
};

/// Keeps Windows from greying out the process's windows and calling them hung
/// while their thread waits for the player. It holds until the process ends.
pub fn keep_windows_clear() {
    // SAFETY: the call takes nothing and only sets a mark on the process.
    unsafe { DisableProcessWindowsGhosting() };
}

/// Shows `text` under `title` with an OK button, on top of other windows,
/// and returns once the player closes it.
pub fn show_information(title: &str, text: &str) {
    let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    let text: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    // SAFETY: both texts are NUL terminated wide strings that outlive the call, and no owner window is passed.
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND,
        );
    }
}
