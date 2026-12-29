//! Patches to the game's code: a cave of the mod's own near the exe and a
//! call pointed at it. Every patch checks the bytes it changes first, and
//! the game's memory is read and written through the process's memory
//! functions, so a wrong guess fails a call instead of faulting. Every write
//! goes through `write_code`, which keeps a register of them, so no two parts
//! of the mod change the same place.

pub mod code;
mod register;
mod spots;

use std::ops::Range;
use std::ptr;

use base::game_build::stamp_from_header;

use self::register::Register;
pub use self::spots::{CallSpot, CodeSpot, Thunk};

use crate::process;
use crate::sys::win32::{
    FlushInstructionCache, GetCurrentProcess, GetModuleHandleW, IMAGE_RUNTIME_FUNCTION_ENTRY,
    MEM_COMMIT, MEM_FREE, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ,
    PAGE_EXECUTE_READWRITE, PAGE_READWRITE, RtlAddFunctionTable, VirtualAlloc, VirtualProtect,
    VirtualQuery,
};

/// The step between the addresses allocations may start at.
const GRANULARITY: usize = 0x1_0000;

/// How far below the exe a cave is looked for, well inside a call's 2 GB
/// reach from anywhere in the exe.
const SEARCH_SPAN: usize = 0x4000_0000;

/// How much of the exe's header is read for its stamp.
const HEADER_BYTES: usize = 0x1000;

/// The length of a near call.
const CALL_LEN: usize = 5;

/// Every place of the game's code the mod has written over.
static WRITTEN: Register = Register::new();

/// Why a patch was not made.
#[derive(Debug, thiserror::Error)]
pub enum PatchError {
    #[error("the bytes at RVA {rva:#X} differ from the build the patch was read from")]
    BytesDiffer { rva: usize },
    #[error("another part of the mod has already changed the bytes at RVA {rva:#X}")]
    Taken { rva: usize },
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

    /// The same for a patch, which has no way on without it.
    pub fn at(self, rva: usize) -> Result<usize, PatchError> {
        self.address(rva).ok_or(PatchError::OutOfReach)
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
            Some(&(rva, bytes)) => Err(self.differs(rva, bytes.len())),
            None => Ok(()),
        }
    }

    /// Why the `len` bytes at `rva` are not the game's own.
    fn differs(self, rva: usize, len: usize) -> PatchError {
        let place = self
            .address(rva)
            .and_then(|at| Some(at..at.checked_add(len)?));
        if place.is_some_and(|place| WRITTEN.holds(&place)) {
            PatchError::Taken { rva }
        } else {
            PatchError::BytesDiffer { rva }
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

    /// A cave with `code` in it.
    pub fn with(image: Image, code: &[u8]) -> Result<Cave, PatchError> {
        let cave = Cave::reserve(image, code.len())?;
        cave.fill(code)?;
        Ok(cave)
    }

    /// A cave that jumps on to `target`, which may lie anywhere.
    pub fn to(image: Image, target: usize) -> Result<Cave, PatchError> {
        Cave::with(image, &code::jump(target))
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
    let site = image.at(rva)?;
    let expected = image.at(expected)?;
    if goes_to(site, |now| now == expected).is_none() {
        return Err(image.differs(rva, CALL_LEN));
    }
    let (operand, bytes) = operand(site, target).ok_or(PatchError::OutOfReach)?;
    write_code(rva, operand, &bytes)
}

/// Puts `target` in front of whatever the call at `rva` in the exe goes to,
/// which is the RVA `expected` or, where a fix has the call already, a cave
/// of the mod's own. `target` is made from where the call goes now, since it
/// goes on there. This is the one way to change a place a second time.
pub fn chain_call(
    image: Image,
    rva: usize,
    expected: usize,
    target: impl FnOnce(usize) -> Option<usize>,
) -> Result<(), PatchError> {
    let site = image.at(rva)?;
    let expected = image.at(expected)?;
    // every cave lies below the exe, and nothing of the game's does
    let now = goes_to(site, |now| now == expected || now < image.base)
        .ok_or(PatchError::BytesDiffer { rva })?;
    let (operand, bytes) = target(now)
        .and_then(|target| operand(site, target))
        .ok_or(PatchError::OutOfReach)?;
    if now == expected {
        write_code(rva, operand, &bytes)
    } else {
        write_over(operand, &bytes)
    }
}

/// Where the call at `site` goes, where it is one and goes where it may.
fn goes_to(site: usize, may: impl Fn(usize) -> bool) -> Option<usize> {
    let mut call = [0; CALL_LEN];
    process::read_memory(site, &mut call)
        .then(|| code::call_target(site, &call))
        .flatten()
        .filter(|now| may(*now))
}

/// Where the call at `site` keeps how far it goes, and what to write there for
/// it to go to `target`.
fn operand(site: usize, target: usize) -> Option<(usize, [u8; 4])> {
    let displacement = code::rel32(site.checked_add(CALL_LEN)?, target)?;
    Some((site.checked_add(1)?, displacement.to_le_bytes()))
}

/// Writes `with` over the exe's bytes at `rva`, after checking they are still
/// `expected`. Both are the same length, and no thread runs the code yet.
pub fn overwrite(image: Image, rva: usize, expected: &[u8], with: &[u8]) -> Result<(), PatchError> {
    if expected.len() != with.len() || !image.holds(rva, expected) {
        return Err(image.differs(rva, expected.len()));
    }
    write_code(rva, image.at(rva)?, with)
}

/// Puts a call to `target` in the place of the instructions `own` at `rva`,
/// whole ones of five bytes or more. The target lies within its reach.
pub fn call_instead(image: Image, rva: usize, own: &[u8], target: usize) -> Result<(), PatchError> {
    instead(image, rva, own, code::call(image.at(rva)?, target))
}

/// The same with a jump, which does not come back.
pub fn jump_instead(image: Image, rva: usize, own: &[u8], target: usize) -> Result<(), PatchError> {
    instead(image, rva, own, code::near_jump(image.at(rva)?, target))
}

fn instead(
    image: Image,
    rva: usize,
    own: &[u8],
    first: Option<[u8; CALL_LEN]>,
) -> Result<(), PatchError> {
    let with = first.and_then(|first| code::in_place_of(own, &first));
    overwrite(image, rva, own, &with.ok_or(PatchError::OutOfReach)?)
}

/// Writes `bytes` over code at `address`, which the caller has checked and
/// nobody has written over before. `rva` names it in an error.
fn write_code(rva: usize, address: usize, bytes: &[u8]) -> Result<(), PatchError> {
    let end = address.checked_add(bytes.len());
    if !WRITTEN.note(address..end.ok_or(PatchError::OutOfReach)?) {
        return Err(PatchError::Taken { rva });
    }
    write_over(address, bytes)
}

/// Writes `bytes` over code at `address`, whether somebody has before or not.
fn write_over(address: usize, bytes: &[u8]) -> Result<(), PatchError> {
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

    type Counts = extern "system" fn();

    /// The cave as an exe of its own, whose RVAs count from its start.
    fn as_exe(cave: &Cave) -> Image {
        Image {
            base: cave.address(),
        }
    }

    /// Where a function lies in that exe. The caves are below the program.
    fn rva_in(cave: &Cave, function: Counts) -> usize {
        function as usize - cave.address()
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
        redirect_call(
            as_exe(&cave),
            CALL_AT,
            rva_in(&cave, first_old),
            first_new as Counts as usize,
        )
        .unwrap();
        run(&cave);
        assert_eq!(FIRST_OLD.load(Ordering::SeqCst), 1);
        assert_eq!(FIRST_NEW.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_place_the_mod_has_changed_is_not_changed_again() {
        extern "system" fn nobody() {}
        let cave = Cave::reserve(Image::main().unwrap(), 64).unwrap();
        let code = caller(&cave, nobody as Counts as usize);
        cave.fill(&code).unwrap();
        let (exe, was) = (as_exe(&cave), rva_in(&cave, nobody));
        let ours = second_old as Counts as usize;
        redirect_call(exe, CALL_AT, was, ours).unwrap();
        // the same call, the bytes around it, and the check before a change
        let call = &code[CALL_AT..CALL_AT + CALL_LEN];
        for refused in [
            redirect_call(exe, CALL_AT, was, ours),
            overwrite(exe, CALL_AT, call, &[code::NOP; CALL_LEN]),
            jump_instead(exe, CALL_AT, call, ours),
            exe.check(&[(0, &code)]),
        ] {
            assert!(matches!(refused, Err(PatchError::Taken { .. })));
        }
        // even where the bytes are the ones expected
        let changed = code::call(cave.address() + CALL_AT, ours).unwrap();
        assert!(matches!(
            overwrite(exe, CALL_AT, &changed, call),
            Err(PatchError::Taken { rva: CALL_AT })
        ));
        // what nobody has touched is free
        assert!(exe.check(&[(0, &code[..CALL_AT])]).is_ok());
    }

    #[test]
    fn one_part_of_the_mod_goes_in_front_of_another() {
        static CALLED: AtomicU32 = AtomicU32::new(0);
        extern "system" fn called() {
            CALLED.fetch_add(1, Ordering::SeqCst);
        }
        let near = Image::main().unwrap();
        let cave = Cave::reserve(near, 64).unwrap();
        cave.fill(&caller(&cave, called as Counts as usize))
            .unwrap();
        let (exe, was) = (as_exe(&cave), rva_in(&cave, called));
        let mut before = called as Counts as usize;
        // the first one finds the game's own target, the second the first one's
        for _ in 0..2 {
            chain_call(exe, CALL_AT, was, |now| {
                assert_eq!(now, before);
                before = Cave::to(exe, now).ok()?.address();
                Some(before)
            })
            .unwrap();
        }
        run(&cave);
        assert_eq!(CALLED.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn instructions_give_way_to_a_call_and_nothing_else_does() {
        static CALLED: AtomicU32 = AtomicU32::new(0);
        extern "system" fn called() {
            CALLED.fetch_add(1, Ordering::SeqCst);
        }
        let cave = Cave::reserve(Image::main().unwrap(), 64).unwrap();
        // room for a call, seven bytes that do nothing, and the way back
        let own = [0x0F, 0x1F, 0x80, 0, 0, 0, 0];
        let mut code = vec![0x48, 0x83, 0xEC, 0x28];
        code.extend(own);
        code.extend([0x48, 0x83, 0xC4, 0x28, 0xC3]);
        cave.fill(&code).unwrap();
        run(&cave);
        call_instead(as_exe(&cave), CALL_AT, &own, called as Counts as usize).unwrap();
        run(&cave);
        assert_eq!(CALLED.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_call_that_goes_elsewhere_is_left_alone() {
        let cave = Cave::reserve(Image::main().unwrap(), 64).unwrap();
        cave.fill(&caller(&cave, second_old as extern "system" fn() as usize))
            .unwrap();
        let result = redirect_call(
            as_exe(&cave),
            CALL_AT,
            rva_in(&cave, first_new),
            first_old as Counts as usize,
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
