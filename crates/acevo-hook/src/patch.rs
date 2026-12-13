//! Patches to the game's code: a cave of the mod's own near the exe and a
//! call pointed at it. Every patch checks the bytes it changes first, and
//! the game's memory is read and written through the process's memory
//! functions, so a wrong guess fails a call instead of faulting.

pub mod code;

use std::ptr;

use acevo_core::game_build::stamp_from_header;
use acevo_sys::win32::{
    FlushInstructionCache, GetCurrentProcess, GetModuleHandleW, IMAGE_RUNTIME_FUNCTION_ENTRY,
    MEM_COMMIT, MEM_FREE, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ,
    PAGE_EXECUTE_READWRITE, PAGE_READWRITE, RtlAddFunctionTable, VirtualAlloc, VirtualProtect,
    VirtualQuery,
};

use crate::process;

/// The step between the addresses allocations may start at.
const GRANULARITY: usize = 0x1_0000;

/// How far below the exe a cave is looked for, well inside a call's 2 GB
/// reach from anywhere in the exe.
const SEARCH_SPAN: usize = 0x4000_0000;

/// How much of the exe's header is read for its stamp.
const HEADER_BYTES: usize = 0x1000;

/// The length of a near call.
const CALL_LEN: usize = 5;

/// Why a patch was not made.
#[derive(Debug, thiserror::Error)]
pub enum PatchError {
    #[error("the bytes at RVA {rva:#X} differ from the build the patch was read from")]
    BytesDiffer { rva: usize },
    #[error("no free memory within reach of the exe for the patch's code")]
    NoCave,
    #[error("the patch's code is out of a call's reach")]
    OutOfReach,
    #[error("Windows refused to make the game's code writable")]
    Protect,
    #[error("the patch could not be written")]
    Write,
}

/// The game's exe as loaded.
#[derive(Clone, Copy, Debug)]
pub struct Image {
    base: usize,
}

impl Image {
    /// The process's exe.
    pub fn main() -> Option<Image> {
        // SAFETY: a null name asks for the exe's own handle and keeps no pointer.
        let module = unsafe { GetModuleHandleW(ptr::null()) };
        (!module.is_null()).then(|| Image {
            base: module.addr(),
        })
    }

    /// The address of an RVA in the exe.
    pub fn address(self, rva: usize) -> Option<usize> {
        self.base.checked_add(rva)
    }

    /// The link time stamp in the loaded exe's header.
    pub fn stamp(self) -> Option<u32> {
        let mut header = vec![0; HEADER_BYTES];
        process::read_memory(self.base, &mut header)
            .then(|| stamp_from_header(&header).ok())
            .flatten()
    }

    /// Whether the exe holds exactly `expected` at `rva`.
    pub fn holds(self, rva: usize, expected: &[u8]) -> bool {
        let mut found = vec![0; expected.len()];
        self.address(rva)
            .is_some_and(|address| process::read_memory(address, &mut found))
            && found == expected
    }

    /// Checks every `(rva, bytes)` pair, naming the first that differs.
    pub fn check(self, runs: &[(usize, &[u8])]) -> Result<(), PatchError> {
        match runs.iter().find(|(rva, bytes)| !self.holds(*rva, bytes)) {
            Some(&(rva, _)) => Err(PatchError::BytesDiffer { rva }),
            None => Ok(()),
        }
    }
}

/// Code of the mod's own, executable, within a call's reach of the exe. It
/// lives as long as the process.
#[derive(Debug)]
pub struct Cave {
    address: usize,
}

impl Cave {
    /// Copies `code` into fresh memory below the exe and makes it executable.
    pub fn place(image: Image, code: &[u8]) -> Result<Cave, PatchError> {
        let memory = free_memory_below(image.base, code.len()).ok_or(PatchError::NoCave)?;
        // SAFETY: the memory is fresh, read and write, and at least the code's length, and nothing else knows of it yet.
        unsafe { ptr::copy_nonoverlapping(code.as_ptr(), memory, code.len()) };
        let mut old = 0;
        // SAFETY: the range is the memory allocated above.
        let protected = unsafe {
            VirtualProtect(
                memory.cast_const().cast(),
                code.len(),
                PAGE_EXECUTE_READ,
                &raw mut old,
            )
        };
        if protected == 0 {
            return Err(PatchError::Protect);
        }
        flush(memory.addr(), code.len());
        Ok(Cave {
            address: memory.expose_provenance(),
        })
    }

    pub fn address(&self) -> usize {
        self.address
    }

    /// Registers the function table entry at `entry_at` in the cave, whose
    /// addresses count from the cave's start, so a stack walk can pass
    /// through the cave's code.
    pub fn register_unwind(&self, entry_at: usize) -> bool {
        let Some(entry) = self.address.checked_add(entry_at) else {
            return false;
        };
        let Ok(base) = u64::try_from(self.address) else {
            return false;
        };
        // SAFETY: the entry and the unwind data it names were written with the code and stay for the life of the process, read only.
        let added = unsafe {
            RtlAddFunctionTable(
                ptr::with_exposed_provenance::<IMAGE_RUNTIME_FUNCTION_ENTRY>(entry),
                1,
                base,
            )
        };
        added != 0
    }
}

/// Points the call at `rva` in the exe at `target`, after checking it still
/// goes to the RVA `expected`.
pub fn redirect_call(
    image: Image,
    rva: usize,
    expected: usize,
    target: usize,
) -> Result<(), PatchError> {
    let differ = PatchError::BytesDiffer { rva };
    let site = image.address(rva).ok_or(PatchError::OutOfReach)?;
    let mut call = [0; CALL_LEN];
    if !process::read_memory(site, &mut call)
        || code::call_target(site, &call) != image.address(expected)
    {
        return Err(differ);
    }
    let next = site.checked_add(CALL_LEN).ok_or(PatchError::OutOfReach)?;
    let displacement = code::rel32(next, target).ok_or(PatchError::OutOfReach)?;
    let mut old = 0;
    // SAFETY: the five bytes are the game's call checked above, inside its loaded exe.
    let writable = unsafe {
        VirtualProtect(
            ptr::without_provenance(site),
            CALL_LEN,
            PAGE_EXECUTE_READWRITE,
            &raw mut old,
        )
    };
    if writable == 0 {
        return Err(PatchError::Protect);
    }
    let written = site
        .checked_add(1)
        .is_some_and(|at| process::write_memory(at, &displacement.to_le_bytes()));
    let mut ignored = 0;
    // SAFETY: puts back the protection read above on the same five bytes. Where it fails the call stays writable, which changes nothing it does.
    unsafe {
        VirtualProtect(
            ptr::without_provenance(site),
            CALL_LEN,
            old,
            &raw mut ignored,
        )
    };
    flush(site, CALL_LEN);
    if written {
        Ok(())
    } else {
        Err(PatchError::Write)
    }
}

/// Fresh read and write memory for `len` bytes, at the first free address
/// below `base` within `SEARCH_SPAN`.
fn free_memory_below(base: usize, len: usize) -> Option<*mut u8> {
    let lowest = base.saturating_sub(SEARCH_SPAN);
    let mut candidate = base.checked_sub(GRANULARITY)? & !(GRANULARITY - 1);
    while candidate > lowest {
        let mut region = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: VirtualQuery fills the struct it is given and keeps no pointer to it.
        let filled = unsafe {
            VirtualQuery(
                ptr::without_provenance(candidate),
                &raw mut region,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if filled == 0 {
            return None;
        }
        if region.State == MEM_FREE {
            // SAFETY: asks for fresh memory at a free address, and fails rather than touch anything already there.
            let memory = unsafe {
                VirtualAlloc(
                    ptr::without_provenance(candidate),
                    len,
                    MEM_RESERVE | MEM_COMMIT,
                    PAGE_READWRITE,
                )
            };
            if !memory.is_null() {
                return Some(memory.cast());
            }
            candidate = candidate.checked_sub(GRANULARITY)?;
        } else {
            candidate = region.AllocationBase.addr().checked_sub(GRANULARITY)? & !(GRANULARITY - 1);
        }
    }
    None
}

/// Makes the processor see code just written.
fn flush(address: usize, len: usize) {
    // SAFETY: GetCurrentProcess only hands back the pseudo handle for this process.
    let this_process = unsafe { GetCurrentProcess() };
    // SAFETY: flushing takes plain values and reads nothing at the address.
    unsafe { FlushInstructionCache(this_process, ptr::without_provenance(address), len) };
}
