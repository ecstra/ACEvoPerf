//! Patches to the game's code: a cave of the mod's own near the exe and a
//! call pointed at it. Every patch checks the bytes it changes first, and
//! the game's memory is read and written through the process's memory
//! functions, so a wrong guess fails a call instead of faulting.

pub mod code;

use std::ops::Range;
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

    /// A library's image, in place of the exe's.
    pub fn of(library: &process::Loaded) -> Image {
        Image { base: library.base }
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

    /// The addresses the exe takes up.
    pub fn span(self) -> Option<Range<usize>> {
        /// Where the header says how far in its second part starts, and
        /// where in there the size of the whole image stands.
        const SECOND: usize = 0x3C;
        const SIZE: usize = 0x50;
        let number = |at: usize| {
            let [number] = process::read_counts(self.address(at)?)?;
            usize::try_from(number).ok()
        };
        let size = number(number(SECOND)?.checked_add(SIZE)?)?;
        Some(self.base..self.address(size)?)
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
    memory: *mut u8,
    len: usize,
}

impl Cave {
    /// Fresh read and write memory for `len` bytes below the exe, which
    /// `fill` turns into code.
    pub fn reserve(image: Image, len: usize) -> Result<Cave, PatchError> {
        let memory = free_memory_below(image.base, len).ok_or(PatchError::NoCave)?;
        Ok(Cave { memory, len })
    }

    /// Copies `code` into the cave and makes it executable, after which it
    /// is read only.
    pub fn fill(&self, code: &[u8]) -> Result<(), PatchError> {
        if code.len() > self.len {
            return Err(PatchError::NoCave);
        }
        // SAFETY: the memory is the cave's own, read and write until this fill, and holds at least the code's length.
        unsafe { ptr::copy_nonoverlapping(code.as_ptr(), self.memory, code.len()) };
        let mut old = 0;
        // SAFETY: the range is the cave's own memory.
        let protected = unsafe {
            VirtualProtect(
                self.memory.cast_const().cast(),
                self.len,
                PAGE_EXECUTE_READ,
                &raw mut old,
            )
        };
        if protected == 0 {
            return Err(PatchError::Protect);
        }
        flush(self.address(), self.len);
        Ok(())
    }

    pub fn address(&self) -> usize {
        self.memory.addr()
    }

    /// Registers the function table entry at `entry_at` in the cave, whose
    /// addresses count from the cave's start, so a stack walk can pass
    /// through the cave's code.
    pub fn register_unwind(&self, entry_at: usize) -> bool {
        if entry_at.saturating_add(size_of::<IMAGE_RUNTIME_FUNCTION_ENTRY>()) > self.len {
            return false;
        }
        let Ok(base) = u64::try_from(self.address()) else {
            return false;
        };
        let entry = self.memory.wrapping_add(entry_at);
        // SAFETY: the entry and the unwind data it names were written by fill and stay for the life of the process, read only.
        let added = unsafe { RtlAddFunctionTable(entry.cast_const().cast(), 1, base) };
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
    let site = image.address(rva).ok_or(PatchError::OutOfReach)?;
    let expected = image.address(expected).ok_or(PatchError::OutOfReach)?;
    retarget_call(site, rva, expected, target)
}

/// Puts `target` in front of whatever the call at `rva` in the exe goes to,
/// which is the RVA `expected` or, where a fix has the call already, a cave
/// of the mod's own. `target` is made from where the call goes now, since it
/// goes on there.
pub fn chain_call(
    image: Image,
    rva: usize,
    expected: usize,
    target: impl FnOnce(usize) -> Option<usize>,
) -> Result<(), PatchError> {
    let site = image.address(rva).ok_or(PatchError::OutOfReach)?;
    let expected = image.address(expected).ok_or(PatchError::OutOfReach)?;
    // every cave lies below the exe, and nothing of the game's does
    let now = goes_to(site, |now| now == expected || now < image.base)
        .ok_or(PatchError::BytesDiffer { rva })?;
    retarget_call(site, rva, now, target(now).ok_or(PatchError::OutOfReach)?)
}

/// Where the call at `site` goes, where it is one and goes where it may.
fn goes_to(site: usize, may: impl Fn(usize) -> bool) -> Option<usize> {
    let mut call = [0; CALL_LEN];
    process::read_memory(site, &mut call)
        .then(|| code::call_target(site, &call))
        .flatten()
        .filter(|now| may(*now))
}

/// Points the call at `site` at `target`, after checking it still goes to
/// `expected`. `rva` names the site in an error.
fn retarget_call(
    site: usize,
    rva: usize,
    expected: usize,
    target: usize,
) -> Result<(), PatchError> {
    let mut call = [0; CALL_LEN];
    if !process::read_memory(site, &mut call) || code::call_target(site, &call) != Some(expected) {
        return Err(PatchError::BytesDiffer { rva });
    }
    let next = site.checked_add(CALL_LEN).ok_or(PatchError::OutOfReach)?;
    let displacement = code::rel32(next, target).ok_or(PatchError::OutOfReach)?;
    let operand = site.checked_add(1).ok_or(PatchError::OutOfReach)?;
    write_code(operand, &displacement.to_le_bytes())
}

/// Writes `with` over the exe's bytes at `rva`, after checking they are still
/// `expected`. Both are the same length, and no thread runs the code yet.
pub fn overwrite(image: Image, rva: usize, expected: &[u8], with: &[u8]) -> Result<(), PatchError> {
    if expected.len() != with.len() || !image.holds(rva, expected) {
        return Err(PatchError::BytesDiffer { rva });
    }
    write_code(image.address(rva).ok_or(PatchError::OutOfReach)?, with)
}

/// Writes `bytes` over code at `address`, which the caller has checked.
fn write_code(address: usize, bytes: &[u8]) -> Result<(), PatchError> {
    let mut old = 0;
    // SAFETY: the bytes are code the caller checked, inside a loaded image or a cave.
    let writable = unsafe {
        VirtualProtect(
            ptr::without_provenance(address),
            bytes.len(),
            PAGE_EXECUTE_READWRITE,
            &raw mut old,
        )
    };
    if writable == 0 {
        return Err(PatchError::Protect);
    }
    let written = process::write_memory(address, bytes);
    let mut ignored = 0;
    // SAFETY: puts back the protection read above on the same bytes. Where it fails the code stays writable, which changes nothing it does.
    unsafe {
        VirtualProtect(
            ptr::without_provenance(address),
            bytes.len(),
            old,
            &raw mut ignored,
        )
    };
    flush(address, bytes.len());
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    static FIRST_OLD: AtomicU32 = AtomicU32::new(0);
    static FIRST_NEW: AtomicU32 = AtomicU32::new(0);
    static SECOND_OLD: AtomicU32 = AtomicU32::new(0);

    extern "system" fn first_old() {
        FIRST_OLD.fetch_add(1, Ordering::SeqCst);
    }

    extern "system" fn first_new() {
        FIRST_NEW.fetch_add(1, Ordering::SeqCst);
    }

    extern "system" fn second_old() {
        SECOND_OLD.fetch_add(1, Ordering::SeqCst);
    }

    /// Where a caller's call starts.
    const CALL_AT: usize = 4;

    /// A function for a cave that makes room for the call's shadow space on
    /// the ABI's alignment, calls `target` at `CALL_AT` and returns.
    fn caller(cave: &Cave, target: usize) -> Vec<u8> {
        let call_end = cave.address() + CALL_AT + CALL_LEN;
        let mut code = vec![0x48, 0x83, 0xEC, 0x28, 0xE8];
        code.extend_from_slice(&code::rel32(call_end, target).unwrap().to_le_bytes());
        code.extend_from_slice(&[0x48, 0x83, 0xC4, 0x28, 0xC3]);
        code
    }

    fn run(cave: &Cave) {
        // SAFETY: the cave holds a whole function of the system ABI that takes and answers nothing.
        let function = unsafe { std::mem::transmute::<*mut u8, extern "system" fn()>(cave.memory) };
        function();
    }

    #[test]
    fn the_exe_reads_as_a_pe_image_with_a_stamp() {
        let image = Image::main().unwrap();
        assert!(image.holds(0, b"MZ"));
        assert!(!image.holds(0, b"ZM"));
        assert!(image.stamp().is_some());
    }

    #[test]
    fn the_exe_s_own_code_lies_in_its_span_and_nothing_else() {
        let image = Image::main().unwrap();
        let span = image.span().unwrap();
        assert_eq!(span.start, image.address(0).unwrap());
        assert!(span.contains(&(first_old as extern "system" fn() as usize)));
        let elsewhere = Box::new(1_u8);
        assert!(!span.contains(&ptr::from_ref(&*elsewhere).addr()));
        assert!(!span.contains(&(GetCurrentProcess as *const () as usize)));
    }

    #[test]
    fn a_check_names_the_first_run_that_differs() {
        let image = Image::main().unwrap();
        assert!(image.check(&[(0, b"MZ")]).is_ok());
        assert!(matches!(
            image.check(&[(0, b"MZ"), (1, b"Q")]),
            Err(PatchError::BytesDiffer { rva: 1 })
        ));
    }

    #[test]
    fn a_retargeted_call_runs_its_new_target() {
        let cave = Cave::reserve(Image::main().unwrap(), 64).unwrap();
        cave.fill(&caller(&cave, first_old as extern "system" fn() as usize))
            .unwrap();
        run(&cave);
        let site = cave.address() + CALL_AT;
        retarget_call(
            site,
            CALL_AT,
            first_old as extern "system" fn() as usize,
            first_new as extern "system" fn() as usize,
        )
        .unwrap();
        run(&cave);
        assert_eq!(FIRST_OLD.load(Ordering::SeqCst), 1);
        assert_eq!(FIRST_NEW.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_call_that_goes_elsewhere_is_left_alone() {
        let cave = Cave::reserve(Image::main().unwrap(), 64).unwrap();
        cave.fill(&caller(&cave, second_old as extern "system" fn() as usize))
            .unwrap();
        let site = cave.address() + CALL_AT;
        let result = retarget_call(
            site,
            CALL_AT,
            first_new as extern "system" fn() as usize,
            first_old as extern "system" fn() as usize,
        );
        assert!(matches!(
            result,
            Err(PatchError::BytesDiffer { rva: CALL_AT })
        ));
        run(&cave);
        assert_eq!(SECOND_OLD.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_call_is_known_by_where_it_may_go() {
        let cave = Cave::reserve(Image::main().unwrap(), 64).unwrap();
        let old = second_old as extern "system" fn() as usize;
        cave.fill(&caller(&cave, old)).unwrap();
        let site = cave.address() + CALL_AT;
        assert_eq!(goes_to(site, |now| now == old), Some(old));
        assert_eq!(goes_to(site, |now| now != old), None);
        // what stands before the call is none
        assert_eq!(goes_to(site - 1, |_| true), None);
        assert_eq!(goes_to(8, |_| true), None);
    }

    #[test]
    fn a_call_of_an_exe_that_is_none_of_the_game_s_is_left_alone() {
        let image = Image::main().unwrap();
        // the exe starts with its header, where no call stands
        let result = chain_call(image, 0, 0x1000, |_| panic!("nothing goes in front"));
        assert!(matches!(result, Err(PatchError::BytesDiffer { rva: 0 })));
    }

    #[test]
    fn code_longer_than_the_cave_is_refused() {
        let cave = Cave::reserve(Image::main().unwrap(), 4).unwrap();
        assert!(matches!(cave.fill(&[0xC3; 5]), Err(PatchError::NoCave)));
    }
}
