//! Takes a time stamp at each call the game's own thread makes on its way
//! through a frame, for a development build. The time from one stamp to the
//! next belongs to the first of them, so all of a frame is covered
//! (BUILD-047).
//!
//! Each call goes to a few bytes of the mod's own first, which note the
//! processor's clock and go on to where the call went. They touch no stack
//! and only the registers a call may lose, so an exception passes the game's
//! frames as it always did.

use std::arch::x86_64::_rdtsc;
use std::mem::offset_of;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, Ordering};

use acevo_sys::game;
use acevo_sys::win32::GetCurrentThreadId;

use crate::patch::{Cave, Image, PatchError, chain_call};

/// How many stamps are kept until they are taken, a power of two.
const ROOM: usize = 8_192;

/// The bytes in front of one call.
const STUB: usize = 96;

/// Where the game's code finds and leaves the stamps of one thread. The
/// offsets below are part of the code in front of each call.
#[repr(C)]
pub(crate) struct Ring {
    /// The one thread that is followed, 0 for none.
    thread: AtomicU32,
    /// How many stamps were left, going round at 2 to the 32.
    left: AtomicU32,
    times: [AtomicU64; ROOM],
    calls: [AtomicU16; ROOM],
}

impl Ring {
    #[expect(
        clippy::large_stack_arrays,
        reason = "the mod's rings are statics, made as it is built"
    )]
    pub(crate) const fn new() -> Ring {
        Ring {
            thread: AtomicU32::new(0),
            left: AtomicU32::new(0),
            times: [const { AtomicU64::new(0) }; ROOM],
            calls: [const { AtomicU16::new(0) }; ROOM],
        }
    }

    /// Follows the thread of this number and no other, or none for 0.
    pub(crate) fn follow(&self, thread: u32) {
        self.thread.store(thread, Ordering::Relaxed);
    }

    /// Hands over what was left from the number `from` on, and answers the
    /// next number and whether all of it was still there.
    pub(crate) fn take(&self, from: u32, each: &mut impl FnMut(Stamp)) -> (u32, bool) {
        let to = self.left.load(Ordering::Relaxed);
        let count = usize::try_from(to.wrapping_sub(from)).unwrap_or(usize::MAX);
        let kept = count.min(ROOM);
        let first = to.wrapping_sub(u32::try_from(kept).unwrap_or(0));
        for step in 0..u32::try_from(kept).unwrap_or(0) {
            let place = usize::try_from(first.wrapping_add(step)).unwrap_or(0) % ROOM;
            if let (Some(at), Some(call)) = (self.times.get(place), self.calls.get(place)) {
                each(Stamp {
                    at: at.load(Ordering::Relaxed),
                    call: call.load(Ordering::Relaxed),
                });
            }
        }
        (to, kept == count)
    }
}

static RING: Ring = Ring::new();

/// How far the stamps were taken.
static TAKEN: AtomicU32 = AtomicU32::new(0);

/// The calls that are stamped, by their number.
static CALLS: OnceLock<Vec<usize>> = OnceLock::new();

/// The moment a call was made, by the processor's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub at: u64,
    /// The call's number, which `place` knows.
    pub call: u16,
}

/// Why no call is stamped.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know the calls of a frame in {0}")]
    NotOnThisBuild(&'static str),
    #[error("the calls of a frame are already stamped")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build, then puts a stamp in front of each call, and answers
/// how many. It goes in behind every fix, since a fix that has one of the
/// calls looks for the game's own target.
pub fn install() -> Result<usize, InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let (pairs, _) = build.frame_calls.as_chunks::<2>();
    if pairs.is_empty() {
        return Err(InstallError::NotOnThisBuild(build.name));
    }
    let places = pairs.iter().map(|[site, _]| *site).collect();
    if CALLS.set(places).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    stamp_calls(image, &RING, pairs)?;
    Ok(pairs.len())
}

/// Puts a stamp for `ring` in front of each call, a place and the thunk it
/// goes to.
pub(crate) fn stamp_calls(
    image: Image,
    ring: &'static Ring,
    pairs: &[[usize; 2]],
) -> Result<(), PatchError> {
    for (number, [site, thunk]) in pairs.iter().enumerate() {
        let number = u16::try_from(number).ok().ok_or(PatchError::NoCave)?;
        let mut made = Ok(());
        chain_call(image, *site, *thunk, |target| {
            let cave = Cave::reserve(image, STUB).ok()?;
            made = cave.fill(&stub(ring, number, target));
            Some(cave.address())
        })?;
        made?;
    }
    Ok(())
}

/// The code in front of one call. `r10`, `r11` and `rax` hold nothing a call
/// passes on, and `rdx` does, so it waits in `r10` for the clock's reading.
fn stub(ring: *const Ring, call: u16, target: usize) -> Vec<u8> {
    let offset = |at: usize| u32::try_from(at).unwrap_or(0).to_le_bytes();
    let mut code = Vec::with_capacity(STUB);
    // mov r11,ring
    code.extend([0x49, 0xBB]);
    code.extend(ring.addr().to_le_bytes());
    // mov r10d,gs:[48h], the thread's number, cmp r10d,[r11], jne
    code.extend([0x65, 0x44, 0x8B, 0x14, 0x25, 0x48, 0, 0, 0]);
    code.extend([0x45, 0x3B, 0x13, 0x75, 0]);
    let from = code.len();
    // mov r10,rdx, rdtsc, shl rdx,32, or rax,rdx, mov rdx,r10
    code.extend([0x49, 0x89, 0xD2, 0x0F, 0x31, 0x48, 0xC1, 0xE2, 0x20]);
    code.extend([0x48, 0x09, 0xD0, 0x4C, 0x89, 0xD2]);
    // mov r10d,[r11+4], and r10d,ROOM-1
    code.extend([0x45, 0x8B, 0x53, 0x04, 0x41, 0x81, 0xE2]);
    code.extend(offset(ROOM - 1));
    // mov [r11+r10*8+times],rax
    code.extend([0x4B, 0x89, 0x84, 0xD3]);
    code.extend(offset(offset_of!(Ring, times)));
    // mov word ptr [r11+r10*2+calls],call
    code.extend([0x66, 0x43, 0xC7, 0x84, 0x53]);
    code.extend(offset(offset_of!(Ring, calls)));
    code.extend(call.to_le_bytes());
    // inc dword ptr [r11+4]
    code.extend([0x41, 0xFF, 0x43, 0x04]);
    // the way past all of it for another thread
    let over = u8::try_from(code.len() - from).unwrap_or(0);
    if let Some(way) = code.get_mut(from - 1) {
        *way = over;
    }
    // jmp [rip], target
    code.extend([0xFF, 0x25, 0, 0, 0, 0]);
    code.extend(target.to_le_bytes());
    code
}

/// Follows the thread that asks, and no other.
pub fn follow() {
    // SAFETY: the call takes nothing and answers a number.
    RING.follow(unsafe { GetCurrentThreadId() });
}

/// The processor's clock now, as a stamp has it.
#[must_use]
pub fn now() -> u64 {
    // SAFETY: every processor that runs the game has the instruction, which reads its clock and nothing else.
    unsafe { _rdtsc() }
}

/// Hands over each stamp since the last taking, and answers whether none was
/// lost. The thread that is followed asks, so none is left meanwhile.
pub fn take(mut each: impl FnMut(Stamp)) -> bool {
    let (next, all) = RING.take(TAKEN.load(Ordering::Relaxed), &mut each);
    TAKEN.store(next, Ordering::Relaxed);
    all
}

/// Where the call of a number stands in the exe.
#[must_use]
pub fn place(call: u16) -> Option<usize> {
    CALLS.get()?.get(usize::from(call)).copied()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// The one test at a time that uses the ring the code writes to.
    static ALONE: Mutex<()> = Mutex::new(());

    type Sum = extern "system" fn(u64, f64, u64, u64, u64, f64) -> f64;

    #[expect(
        clippy::cast_precision_loss,
        reason = "the numbers of the test are small"
    )]
    extern "system" fn sum(
        first: u64,
        second: f64,
        third: u64,
        fourth: u64,
        fifth: u64,
        sixth: f64,
    ) -> f64 {
        let whole = first + 100 * third + 1_000 * fourth + 10_000 * fifth;
        whole as f64 + 10.0 * second + 1e5 * sixth
    }

    fn taken(from: u32) -> (Vec<Stamp>, u32, bool) {
        let mut own = Vec::new();
        let (next, all) = RING.take(from, &mut |stamp| own.push(stamp));
        (own, next, all)
    }

    #[test]
    fn a_stamped_call_gets_all_it_was_given_and_leaves_its_time() {
        let _alone = ALONE.lock().unwrap();
        let code = stub(&raw const RING, 517, sum as Sum as usize);
        assert!(code.len() <= STUB);
        let cave = Cave::reserve(Image::main().unwrap(), STUB).unwrap();
        cave.fill(&code).unwrap();
        let cave = std::ptr::with_exposed_provenance::<()>(cave.address());
        // SAFETY: the cave holds code that goes on to a function of this very type and changes nothing on the way.
        let call = unsafe { std::mem::transmute::<*const (), Sum>(cave) };

        RING.thread.store(0, Ordering::Relaxed);
        let from = RING.left.load(Ordering::Relaxed);
        assert!((call(1, 2.0, 3, 4, 5, 6.0) - 654_321.0).abs() < 1e-9);
        assert_eq!(taken(from), (vec![], from, true));

        follow();
        let before = now();
        assert!((call(1, 2.0, 3, 4, 5, 6.0) - 654_321.0).abs() < 1e-9);
        let behind = now();
        let (own, next, all) = taken(from);
        assert!(all);
        assert_eq!(next, from.wrapping_add(1));
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].call, 517);
        assert!((before..=behind).contains(&own[0].at), "{own:?}");

        // more than there is room for, and the newest are the ones that stay
        for _ in 0..ROOM + 3 {
            call(0, 0.0, 0, 0, 0, 0.0);
        }
        let (own, last, all) = taken(next);
        assert!(!all);
        assert_eq!(own.len(), ROOM);
        assert_eq!(
            last,
            next.wrapping_add(3)
                .wrapping_add(u32::try_from(ROOM).unwrap())
        );
        assert!(own.windows(2).all(|two| two[0].at <= two[1].at));
        RING.thread.store(0, Ordering::Relaxed);
    }

    #[test]
    fn what_goes_round_is_handed_over_in_order() {
        let ring = Ring::new();
        let start = u32::MAX - 1;
        for (step, at) in (0_u32..).zip([70, 80, 90]) {
            let place = usize::try_from(start.wrapping_add(step)).unwrap() % ROOM;
            ring.times[place].store(at, Ordering::Relaxed);
            ring.calls[place].store(u16::try_from(at / 10).unwrap(), Ordering::Relaxed);
        }
        ring.left.store(start.wrapping_add(3), Ordering::Relaxed);
        let mut own = Vec::new();
        let (next, all) = ring.take(start, &mut |stamp| own.push((stamp.at, stamp.call)));
        assert_eq!((next, all), (1, true));
        assert_eq!(own, [(70, 7), (80, 8), (90, 9)]);
    }

    #[test]
    fn an_exe_whose_calls_nobody_knows_is_left_alone() {
        assert!(matches!(
            install(),
            Err(InstallError::OtherBuild(_) | InstallError::NoStamp)
        ));
        assert_eq!(place(0), None);
    }
}
