//! The game's windows and the keys held over them, as Windows sees them.

use std::ptr;

use crate::sys::win32::{
    BOOL, EnumWindows, GetAsyncKeyState, GetCurrentProcessId, GetForegroundWindow,
    GetWindowThreadProcessId, HWND, IsHungAppWindow, LPARAM, MB_ICONERROR, MB_ICONINFORMATION, MSG,
    MessageBeep, PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW, VIRTUAL_KEY, VK_CONTROL, VK_F6,
    VK_F7, VK_F8, VK_F9, VK_SHIFT,
};

use crate::guard::guard;
use crate::process;

/// A key a development build listens to. F5 is not among them, since G-Helper
/// takes Ctrl+Shift+F5 to change how the fans run, whoever is in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Control,
    Shift,
    F6,
    F7,
    F8,
    F9,
}

impl Key {
    fn code(self) -> VIRTUAL_KEY {
        match self {
            Key::Control => VK_CONTROL,
            Key::Shift => VK_SHIFT,
            Key::F6 => VK_F6,
            Key::F7 => VK_F7,
            Key::F8 => VK_F8,
            Key::F9 => VK_F9,
        }
    }
}

/// What a sound tells the driver, who has no eyes for a log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Done,
    Refused,
}

/// Plays one of Windows' own sounds and returns at once.
pub fn play(sound: Sound) {
    let kind = match sound {
        Sound::Done => MB_ICONINFORMATION,
        Sound::Refused => MB_ICONERROR,
    };
    // SAFETY: MessageBeep takes the sound's number and queues it. Where it cannot, nothing is heard, which is all it is for.
    unsafe { MessageBeep(kind) };
}

/// Has the windows of the calling thread answer what other threads sent them
/// and wait for, for a thread that waits for one of those. What stands in
/// the thread's queue of messages stays there.
pub fn answer_other_threads() {
    let mut message = MSG::default();
    // SAFETY: the message outlives the call, which writes into it only where it finds one.
    unsafe {
        PeekMessageW(
            &raw mut message,
            ptr::null_mut(),
            0,
            0,
            PM_NOREMOVE | PM_QS_SENDMESSAGE,
        )
    };
}

/// Whether every one of `keys` is held down while a window of the game's own
/// is in front, so keys meant for another program are not heard.
pub fn keys_held(keys: &[Key]) -> bool {
    keys.iter().all(|key| {
        // SAFETY: a plain query on a virtual key's number.
        let state = unsafe { GetAsyncKeyState(i32::from(key.code())) };
        state < 0
    }) && in_front()
}

/// Whether the window in front is one of this process's own.
fn in_front() -> bool {
    // SAFETY: GetForegroundWindow takes nothing and answers null where no window is in front.
    let window = unsafe { GetForegroundWindow() };
    let mut owner = 0;
    // SAFETY: a plain query on a window handle, which answers 0 for one that has gone.
    let thread = unsafe { GetWindowThreadProcessId(window, &raw mut owner) };
    // SAFETY: GetCurrentProcessId takes nothing and only reads the process's id.
    thread != 0 && owner == unsafe { GetCurrentProcessId() }
}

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
