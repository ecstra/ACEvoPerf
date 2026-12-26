//! The group of threads the game's drawing is shared by, at each known
//! build's own spots (BUILD-047). The frame loop asks for the group once a
//! frame, on the game's own thread. That is where another number of threads
//! is started, by the function the game itself uses while it loads.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use acevo_sys::game::{self, DrawThreads, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite, redirect_call};

/// Answers the group of what holds the renderer.
type Ask = unsafe extern "system-unwind" fn(holder: usize) -> usize;

/// Ends a group's threads and starts one for each entry of a list.
type Again = unsafe extern "system-unwind" fn(group: usize, list: *const List);

/// A list of the game's, its start, its end and the end of its memory.
#[repr(C)]
struct List([*const u64; 3]);

/// The processors a thread may run on, all of them, as the game has it.
const ANY: u64 = u64::MAX;

/// What the group looks like as a frame starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    /// How many threads it has.
    pub threads: usize,
    /// How many pieces of passes the last frame was cut into.
    pub pieces: usize,
    /// Whether the game's own way is asked for.
    pub rests: bool,
}

/// Says how many threads the group is to have, or nothing where it stays as
/// it is. It is asked once a frame on the game's own thread.
pub type Policy = fn(Group) -> Option<usize>;

struct Installed {
    ask: Ask,
    again: Again,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// The most pieces of a pass as they stand in the game's code now.
static CUT: AtomicU8 = AtomicU8::new(DrawThreads::CUT);

/// Whether the game's own way is asked for.
static RESTS: AtomicBool = AtomicBool::new(false);

/// Why the game keeps its own number of threads.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know the threads that draw in {0}")]
    NotOnThisBuild(&'static str),
    #[error("the threads that draw are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then asks `policy` once a frame.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (image, draw) = places()?;
    image.check(&[
        (draw.ask.run, draw.ask.bytes),
        (draw.ask.thunk, &draw.ask_thunk_bytes),
        (draw.ask_function, &draw.ask_function_bytes),
        (draw.again.at, &draw.again.jump),
        (draw.again.function, draw.again.bytes),
        (draw.threads, &draw.threads_bytes),
        (draw.cut, &draw.cut_bytes),
        (draw.taken, &draw.taken_bytes),
        (draw.lists, &draw.lists_bytes),
    ])?;
    let address = |at| image.address(at).ok_or(PatchError::OutOfReach);
    let (ask, again) = (address(draw.ask.thunk)?, address(draw.again.at)?);
    let installed = Installed {
        // SAFETY: the thunk goes to the function whose bytes were checked above, which reads a pointer of its one argument and answers in `rax`.
        ask: unsafe { std::mem::transmute::<usize, Ask>(ask) },
        // SAFETY: the thunk goes to the function whose bytes were checked above, which takes the group and the list and answers nothing.
        again: unsafe { std::mem::transmute::<usize, Again>(again) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    let ours: Ask = on_ask;
    cave.fill(&code::jump(ours as usize))?;
    let call = draw.ask.run.checked_add(draw.ask.call_at);
    let call = call.ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, draw.ask.thunk, cave.address())?;
    Ok(())
}

fn places() -> Result<(Image, &'static DrawThreads), InstallError> {
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let draw = build
        .draw_threads
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    Ok((image, draw))
}

/// Has the game cut a pass into up to `most` pieces. The number is one byte
/// of an instruction, so a thread that runs it meanwhile sees the old one or
/// the new one.
pub fn cut(most: u8) -> Result<(), InstallError> {
    let now = CUT.load(Ordering::Relaxed);
    if now == most {
        return Ok(());
    }
    let (image, draw) = places()?;
    let at = draw.cut.checked_add(draw.cut_most_at);
    overwrite(image, at.ok_or(PatchError::OutOfReach)?, &[now], &[most])?;
    CUT.store(most, Ordering::Relaxed);
    Ok(())
}

/// Asks for the game's own way, or for the mod's again, for a test that
/// holds one against the other. The policy hears of it with the next frame.
pub fn rest(rests: bool) {
    RESTS.store(rests, Ordering::Relaxed);
}

/// The frame loop asks for the group.
unsafe extern "system-unwind" fn on_ask(holder: usize) -> usize {
    let Some(installed) = INSTALLED.get() else {
        return 0;
    };
    // SAFETY: the game's own function with the argument the game passed.
    let group = unsafe { (installed.ask)(holder) };
    // SAFETY: the group is the renderer's own, which stands from one frame to the next, and only this thread starts and ends its threads.
    let own = unsafe { look(group) };
    let wanted = guard(None, || (installed.policy)(own));
    if let Some(wanted) = wanted.filter(|wanted| *wanted > 0) {
        let masks = vec![ANY; wanted];
        let std::ops::Range { start, end } = masks.as_ptr_range();
        let list = List([start, end, end]);
        // SAFETY: the game's own function, on the thread the game calls it on, with a list it reads the start and the end of and keeps nothing from.
        unsafe { (installed.again)(group, &raw const list) };
    }
    group
}

/// # Safety
///
/// `group` is the drawing group of a renderer of the game's.
unsafe fn look(group: usize) -> Group {
    let place = |at: usize| std::ptr::with_exposed_provenance::<usize>(at);
    let threads = place(group.wrapping_add(layout::GROUP_THREADS));
    // SAFETY: the start and the end of the group's threads stand there, as the caller's contract says.
    let [start, end] = unsafe { threads.cast::<[usize; 2]>().read() };
    let renderer = group.wrapping_sub(layout::RENDERER_DRAW_GROUP);
    let pieces = place(renderer.wrapping_add(layout::RENDERER_PIECES));
    // SAFETY: as above, for the renderer's count, which no pass changes before the frame draws.
    let pieces = unsafe { pieces.cast::<i32>().read() };
    Group {
        threads: end.saturating_sub(start) / layout::GROUP_THREAD_LEN,
        pieces: usize::try_from(pieces).unwrap_or(0),
        rests: RESTS.load(Ordering::Relaxed),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;

    use super::*;

    /// A renderer with its count of pieces and its group.
    const WORDS: usize = (layout::RENDERER_DRAW_GROUP + layout::GROUP_THREADS) / 8 + 2;

    static TOLD: Mutex<Vec<(usize, Vec<u64>)>> = Mutex::new(Vec::new());
    static WANTED: AtomicUsize = AtomicUsize::new(0);
    static SEEN: Mutex<Vec<Group>> = Mutex::new(Vec::new());

    /// The holder is the renderer itself here.
    unsafe extern "system-unwind" fn ask(holder: usize) -> usize {
        holder + layout::RENDERER_DRAW_GROUP
    }

    unsafe extern "system-unwind" fn again(group: usize, list: *const List) {
        // SAFETY: the hook hands over a list of its own.
        let List([start, end, room]) = unsafe { list.read() };
        assert_eq!(end, room);
        let count = (end.addr() - start.addr()) / size_of::<u64>();
        // SAFETY: as above, the list's memory holds that many.
        let masks = unsafe { std::slice::from_raw_parts(start, count) };
        TOLD.lock().unwrap().push((group, masks.to_vec()));
    }

    fn policy(group: Group) -> Option<usize> {
        SEEN.lock().unwrap().push(group);
        match WANTED.load(Ordering::Relaxed) {
            99 => panic!("the policy fails"),
            wanted => (wanted < 90).then_some(wanted),
        }
    }

    #[test]
    fn the_group_is_started_anew_only_where_the_policy_says_so() {
        let installed = Installed { ask, again, policy };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(matches!(
            install(policy),
            Err(InstallError::AlreadyInstalled)
        ));
        let mut renderer = vec![0_usize; WORDS];
        renderer[layout::RENDERER_PIECES / 8] = 21;
        let threads = (layout::RENDERER_DRAW_GROUP + layout::GROUP_THREADS) / 8;
        renderer[threads] = 0x5000;
        renderer[threads + 1] = 0x5000 + 5 * layout::GROUP_THREAD_LEN;
        let holder = renderer.as_ptr().expose_provenance();
        let group = holder + layout::RENDERER_DRAW_GROUP;
        for (wanted, rests, told) in [
            (90, false, vec![]),
            (0, true, vec![]),
            (3, true, vec![(group, vec![u64::MAX; 3])]),
            // a policy that fails changes nothing
            (99, false, vec![]),
        ] {
            let own = Group {
                threads: 5,
                pieces: 21,
                rests,
            };
            rest(rests);
            WANTED.store(wanted, Ordering::Relaxed);
            // SAFETY: the stand ins and the look only read the renderer above.
            assert_eq!(unsafe { on_ask(holder) }, group);
            assert_eq!(std::mem::take(&mut *TOLD.lock().unwrap()), told);
            assert_eq!(std::mem::take(&mut *SEEN.lock().unwrap()), [own]);
        }
        // the cut as it stands needs no write, and this exe is none of the game's
        assert!(cut(DrawThreads::CUT).is_ok());
        assert!(matches!(
            cut(DrawThreads::CUT + 1),
            Err(InstallError::OtherBuild(_) | InstallError::NoStamp)
        ));
    }
}
