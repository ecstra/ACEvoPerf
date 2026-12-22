//! The process's own memory, as Task Manager counts it, and the modules and
//! threads it holds.

use std::ptr;

use acevo_sys::win32::{
    CloseHandle, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetCurrentProcess, GetModuleFileNameW,
    GetModuleHandleExW, GetThreadDescription, HMODULE, K32GetProcessMemoryInfo, LocalFree,
    OpenThread, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX, PWSTR, ReadProcessMemory,
    THREAD_QUERY_LIMITED_INFORMATION, WriteProcessMemory,
};

/// The longest module path or thread name read, in UTF-16 units.
const LONGEST_TEXT: usize = 520;

/// The process's committed memory and working set, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessMemory {
    pub commit: u64,
    pub working_set: u64,
}

/// The process's memory now, or `None` where Windows does not answer.
pub fn process_memory() -> Option<ProcessMemory> {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = u32::try_from(size_of::<PROCESS_MEMORY_COUNTERS_EX>()).ok()?;
    // SAFETY: GetCurrentProcess only hands back the pseudo handle for this process.
    let this_process = unsafe { GetCurrentProcess() };
    // SAFETY: the counters live on this stack for the call, and the size names the extended struct they are.
    let answered = unsafe {
        K32GetProcessMemoryInfo(
            this_process,
            (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
            size,
        )
    };
    (answered != 0).then(|| ProcessMemory {
        commit: u64::try_from(counters.PrivateUsage).unwrap_or(u64::MAX),
        working_set: u64::try_from(counters.WorkingSetSize).unwrap_or(u64::MAX),
    })
}

/// Copies the process's memory at `address` into `buffer` and answers
/// whether every byte was read. Memory that cannot be read fails the call
/// rather than faulting, so the game's crash logger never sees it.
pub fn read_memory(address: usize, buffer: &mut [u8]) -> bool {
    let mut read = 0;
    // SAFETY: GetCurrentProcess only hands back the pseudo handle for this process.
    let this_process = unsafe { GetCurrentProcess() };
    // SAFETY: Windows checks the source range itself and fails where it cannot be read, and writes no more than the buffer's length into the buffer.
    let answered = unsafe {
        ReadProcessMemory(
            this_process,
            ptr::without_provenance(address),
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            &raw mut read,
        )
    };
    answered != 0 && read == buffer.len()
}

/// The pointer at `address`.
pub(crate) fn read_pointer(address: usize) -> Option<usize> {
    let mut bytes = [0; size_of::<usize>()];
    read_memory(address, &mut bytes).then(|| usize::from_le_bytes(bytes))
}

/// `N` little endian words at `address`.
pub(crate) fn read_words<const N: usize>(address: usize) -> Option<[u64; N]> {
    let mut bytes = [[0_u8; 8]; N];
    read_memory(address, bytes.as_flattened_mut()).then(|| bytes.map(u64::from_le_bytes))
}

/// `N` little endian counts at `address`.
pub(crate) fn read_counts<const N: usize>(address: usize) -> Option<[u32; N]> {
    let mut bytes = [[0_u8; 4]; N];
    read_memory(address, bytes.as_flattened_mut()).then(|| bytes.map(u32::from_le_bytes))
}

/// Copies `bytes` into the process's memory at `address` and answers
/// whether every byte was written. Memory that cannot be written fails the
/// call rather than faulting.
pub fn write_memory(address: usize, bytes: &[u8]) -> bool {
    let mut written = 0;
    // SAFETY: GetCurrentProcess only hands back the pseudo handle for this process.
    let this_process = unsafe { GetCurrentProcess() };
    // SAFETY: Windows checks the target range itself and fails where it cannot be written, and reads no more than the slice's length from it.
    let answered = unsafe {
        WriteProcessMemory(
            this_process,
            ptr::without_provenance(address),
            bytes.as_ptr().cast(),
            bytes.len(),
            &raw mut written,
        )
    };
    answered != 0 && written == bytes.len()
}

/// A module loaded in the process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    /// The file name, without its folder.
    pub name: String,
    pub base: usize,
}

/// The module whose image holds `address`, where one does.
pub fn module_at(address: usize) -> Option<Module> {
    let mut module: HMODULE = ptr::null_mut();
    // SAFETY: with FROM_ADDRESS the name is read as an address inside a module and never as text, and UNCHANGED_REFCOUNT takes no reference that would need freeing.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            ptr::without_provenance(address),
            &raw mut module,
        )
    };
    if found == 0 {
        return None;
    }
    let mut path = [0_u16; LONGEST_TEXT];
    let room = u32::try_from(path.len()).ok()?;
    // SAFETY: the buffer holds `room` UTF-16 units and the call writes no more.
    let length = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), room) };
    let path = String::from_utf16_lossy(path.get(..usize::try_from(length).ok()?)?);
    let name = path.rsplit('\\').next().filter(|name| !name.is_empty())?;
    Some(Module {
        name: name.to_owned(),
        base: module.addr(),
    })
}

/// The name a thread was given, where it still runs and has one.
pub fn thread_name(id: u32) -> Option<String> {
    // SAFETY: OpenThread takes plain values and answers a handle or null.
    let thread = unsafe { OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, id) };
    if thread.is_null() {
        return None;
    }
    let mut text: PWSTR = ptr::null_mut();
    // SAFETY: the handle was opened above with the access the call needs, and it fills the pointer it is given.
    let result = unsafe { GetThreadDescription(thread, &raw mut text) };
    // SAFETY: the handle was opened above and is closed once, here.
    unsafe { CloseHandle(thread) };
    if result < 0 || text.is_null() {
        return None;
    }
    let name = wide_text(text);
    // SAFETY: Windows allocated the text with LocalAlloc for the caller to free, and it is freed once, here.
    unsafe { LocalFree(text.cast()) };
    name.filter(|name| !name.is_empty())
}

/// The text up to its NUL, read no further than `LONGEST_TEXT` units.
fn wide_text(text: PWSTR) -> Option<String> {
    let mut units = Vec::new();
    while units.len() < LONGEST_TEXT {
        // SAFETY: the text ends in a NUL and no unit past it is read, so the offset stays inside it.
        let at = unsafe { text.add(units.len()) };
        // SAFETY: as above, `at` points at a unit of the text.
        let unit = unsafe { at.read() };
        if unit == 0 {
            return Some(String::from_utf16_lossy(&units));
        }
        units.push(unit);
    }
    None
}
