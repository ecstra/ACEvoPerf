//! The process's own memory, as Task Manager counts it.

use acevo_sys::win32::{
    GetCurrentProcess, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};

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
