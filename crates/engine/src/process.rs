//! The process's own memory, as Task Manager counts it, and the modules and
//! threads it holds.

use std::ptr;

use crate::sys::win32::{
    CloseHandle, CreateToolhelp32Snapshot, FILETIME, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetCurrentProcess, GetCurrentProcessId,
    GetCurrentThread, GetModuleFileNameW, GetModuleHandleExW, GetProcessAffinityMask,
    GetThreadDescription, GetThreadTimes, HMODULE, INVALID_HANDLE_VALUE, K32EnumProcessModules,
    K32GetProcessMemoryInfo, LocalFree, OpenThread, PROCESS_MEMORY_COUNTERS,
    PROCESS_MEMORY_COUNTERS_EX, PWSTR, ReadProcessMemory, SetThreadPriority, TH32CS_SNAPTHREAD,
    THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_LOWEST, THREAD_QUERY_LIMITED_INFORMATION,
    THREADENTRY32, Thread32First, Thread32Next, WriteProcessMemory,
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
pub fn read_pointer(address: usize) -> Option<usize> {
    let mut bytes = [0; size_of::<usize>()];
    read_memory(address, &mut bytes).then(|| usize::from_le_bytes(bytes))
}

/// `N` little endian words at `address`.
pub fn read_words<const N: usize>(address: usize) -> Option<[u64; N]> {
    let mut bytes = [[0_u8; 8]; N];
    read_memory(address, bytes.as_flattened_mut()).then(|| bytes.map(u64::from_le_bytes))
}

/// `N` little endian counts at `address`.
pub fn read_counts<const N: usize>(address: usize) -> Option<[u32; N]> {
    let mut bytes = [[0_u8; 4]; N];
    read_memory(address, bytes.as_flattened_mut()).then(|| bytes.map(u32::from_le_bytes))
}

/// Copies `bytes` into the process's memory at `address` and answers
/// whether every byte was written. Memory that cannot be written fails the
/// call rather than faulting.
///
/// Windows looks at the whole block the address is in, and the game's memory
/// comes in blocks of a gigabyte from mimalloc. So this is for an install
/// or a test, and never for what the game keeps from frame to frame.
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

/// A module loaded in the process, with the whole path of its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded {
    pub path: String,
    pub base: usize,
}

impl Loaded {
    /// The file name, without its folder.
    pub fn name(&self) -> &str {
        self.path
            .rsplit_once('\\')
            .map_or(&self.path, |(_, name)| name)
    }

    /// The folder, with the stroke behind it.
    pub fn folder(&self) -> &str {
        self.path.strip_suffix(self.name()).unwrap_or_default()
    }
}

/// All modules loaded in the process, the exe first.
pub fn modules() -> Vec<Loaded> {
    /// More than any game loads.
    const MOST: usize = 1_024;
    let mut handles: Vec<HMODULE> = vec![ptr::null_mut(); MOST];
    let room = u32::try_from(size_of_val(handles.as_slice())).unwrap_or(0);
    let mut needed = 0;
    // SAFETY: GetCurrentProcess only hands back the pseudo handle for this process.
    let this_process = unsafe { GetCurrentProcess() };
    // SAFETY: the list has room for so many bytes and the call writes no more.
    let answered =
        unsafe { K32EnumProcessModules(this_process, handles.as_mut_ptr(), room, &raw mut needed) };
    if answered == 0 {
        return Vec::new();
    }
    let count = usize::try_from(needed).unwrap_or(0) / size_of::<HMODULE>();
    handles.truncate(count);
    handles
        .into_iter()
        .filter_map(|module| {
            let mut path = [0_u16; LONGEST_TEXT];
            let room = u32::try_from(path.len()).ok()?;
            // SAFETY: the buffer holds `room` UTF-16 units and the call writes no more. A module that is gone by now has no name.
            let length = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), room) };
            let path = path.get(..usize::try_from(length).ok()?)?;
            (!path.is_empty()).then(|| Loaded {
                path: String::from_utf16_lossy(path),
                base: module.addr(),
            })
        })
        .collect()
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

/// The threads of this process whose name holds `part`, each with its name.
/// It asks Windows for the threads of the whole machine, which takes a few
/// milliseconds.
pub fn threads_named(part: &str) -> Vec<(u32, String)> {
    // SAFETY: the call takes plain values and answers a handle, or -1.
    let threads = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if threads == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    // SAFETY: the call takes nothing and answers a number.
    let this_process = unsafe { GetCurrentProcessId() };
    let mut entry = THREADENTRY32 {
        dwSize: u32::try_from(size_of::<THREADENTRY32>()).unwrap_or(0),
        ..THREADENTRY32::default()
    };
    let mut own = Vec::new();
    // SAFETY: the handle is the one made above, and the entry says its own size and outlives the call.
    let mut more = unsafe { Thread32First(threads, &raw mut entry) };
    while more != 0 {
        if entry.th32OwnerProcessID == this_process {
            own.push(entry.th32ThreadID);
        }
        // SAFETY: as for the first one.
        more = unsafe { Thread32Next(threads, &raw mut entry) };
    }
    // SAFETY: the handle was made above and is closed once, here.
    unsafe { CloseHandle(threads) };
    own.into_iter()
        .filter_map(|id| Some((id, thread_name(id)?)))
        .filter(|(_, name)| name.contains(part))
        .collect()
}

/// How long a thread has run since it started, in the kernel and outside of
/// it, in 100 ns, where it still runs.
pub fn thread_time(id: u32) -> Option<[u64; 2]> {
    // SAFETY: OpenThread takes plain values and answers a handle or null.
    let thread = unsafe { OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, id) };
    if thread.is_null() {
        return None;
    }
    let [mut made, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: the handle was opened above with the access the call needs, and it fills the four places it is given.
    let answered = unsafe {
        GetThreadTimes(
            thread,
            &raw mut made,
            &raw mut ended,
            &raw mut kernel,
            &raw mut user,
        )
    };
    // SAFETY: the handle was opened above and is closed once, here.
    unsafe { CloseHandle(thread) };
    let whole =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    (answered != 0).then(|| [whole(kernel), whole(user)])
}

/// How many logical processors the process may run on, or `None` where
/// Windows does not answer.
pub fn processors() -> Option<usize> {
    let [mut own, mut all] = [0_usize; 2];
    // SAFETY: GetCurrentProcess only hands back the pseudo handle for this process.
    let this_process = unsafe { GetCurrentProcess() };
    // SAFETY: the call fills the two masks it is given.
    let answered = unsafe { GetProcessAffinityMask(this_process, &raw mut own, &raw mut all) };
    let count = usize::try_from(own.count_ones()).unwrap_or(0);
    (answered != 0 && count > 0).then_some(count)
}

/// Has the calling thread give way to the game's from now on. One that is not
/// allowed to stays as it was.
pub fn give_way() {
    // SAFETY: the pseudo handle always means the calling thread.
    let own = unsafe { GetCurrentThread() };
    // SAFETY: the handle is the calling thread's own.
    unsafe { SetThreadPriority(own, THREAD_PRIORITY_LOWEST) };
}

/// Has the calling thread come before most others from now on, for one that
/// others wait for and that never works long.
pub fn hurry() {
    // SAFETY: the pseudo handle always means the calling thread.
    let own = unsafe { GetCurrentThread() };
    // SAFETY: the handle is the calling thread's own.
    unsafe { SetThreadPriority(own, THREAD_PRIORITY_HIGHEST) };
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

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    #[test]
    fn a_thread_that_works_has_a_time_that_grows() {
        // SAFETY: the call takes nothing and answers a number.
        let own = unsafe { crate::sys::win32::GetCurrentThreadId() };
        let whole = || thread_time(own).unwrap().iter().sum::<u64>();
        let before = whole();
        let start = std::time::Instant::now();
        // Windows counts in steps of up to 16 ms
        while start.elapsed().as_millis() < 5_000 && whole() == before {
            std::hint::spin_loop();
        }
        assert!(whole() > before);
        assert_eq!(thread_time(0), None);
    }

    #[test]
    fn the_test_runs_on_at_least_one_processor() {
        let all = thread::available_parallelism().unwrap().get();
        assert!((1..=all).contains(&processors().unwrap()));
    }

    #[test]
    fn the_threads_of_a_name_are_found_and_no_other() {
        let (say, heard) = mpsc::channel();
        let (go, may) = mpsc::channel::<()>();
        let worker = thread::Builder::new()
            .name("Some Worker 7".to_owned())
            .spawn(move || {
                // SAFETY: the call takes nothing and answers a number.
                say.send(unsafe { crate::sys::win32::GetCurrentThreadId() })
                    .unwrap();
                may.recv().unwrap();
            })
            .unwrap();
        let id = heard.recv().unwrap();
        let found = threads_named(" Worker ");
        assert!(
            found.contains(&(id, "Some Worker 7".to_owned())),
            "{found:?}"
        );
        assert!(found.iter().all(|(_, name)| name.contains(" Worker ")));
        assert_eq!(threads_named("nobody is called so"), []);
        go.send(()).unwrap();
        worker.join().unwrap();
    }
}
