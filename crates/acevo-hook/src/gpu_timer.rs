//! The development build's GPU timer. It learns the game's device from the
//! first DirectStorage queue the game creates, hooks the
//! `ExecuteCommandLists` slot every queue of that device's kind shares, and
//! places timestamp queries between the game's own command lists. A thread
//! of the diagnostics calls `service` to build each queue's timer and read
//! back the finished timings. Beside the arithmetic in `plan`, it only calls
//! into Direct3D 12 and DirectStorage, so a launch of the game and the test
//! run by hand against a real GPU prove it.

mod plan;

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use acevo_sys::d3d12::{
    D3D12_COMMAND_LIST_TYPE_COMPUTE, D3D12_COMMAND_LIST_TYPE_DIRECT, ExecuteCommandLists,
};
use acevo_sys::dstorage::{CreateQueue, DStorageQueueDesc};
use acevo_sys::win32::{GUID, HRESULT, PAGE_READWRITE, VirtualProtect};

pub(crate) use engine::com;

use crate::clock;
use crate::guard::guard;
use crate::process;
use com::Owned;

/// The most queues the timer keeps apart. Others pass through untimed.
const MOST_QUEUES: usize = 8;
/// Submissions a queue can have in flight on the GPU at once.
const ENTRIES: usize = 128;
/// Stamps a submission can take, one more than the lists it times. The game
/// hands over some 65 lists of a frame at once and the mod adds up to 20.
const MOST_STAMPS: usize = 128;
/// Stamp lists a queue starts with, and the most it grows to.
const FIRST_LISTS: usize = 256;
const MOST_LISTS: usize = 4096;
/// How often the GPU clock is read against the performance counter.
const CALIBRATION_PERIOD: Duration = Duration::from_secs(1);
/// `IDStorageFactory::CreateQueue` and `ID3D12CommandQueue::ExecuteCommandLists`.
const CREATE_QUEUE_SLOT: usize = 3;
const EXECUTE_SLOT: usize = 10;
const SLOT_BYTES: usize = size_of::<usize>();

/// Why the timer could not hook what it needed.
#[derive(Debug, thiserror::Error)]
pub enum GpuTimerError {
    #[error("DirectStorage handed back no factory")]
    NoFactory,
    #[error("the {0} slot holds an address in no loaded module")]
    Outside(&'static str),
    #[error("Windows refused to make the {0} slot writable")]
    Protect(&'static str),
    #[error("the {0} slot could not be read or written")]
    Write(&'static str),
    #[error("the game's device could not make a {0}")]
    Create(&'static str),
}

/// The kinds of queue the timer times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueKind {
    Direct,
    Compute,
}

impl QueueKind {
    pub fn name(self) -> &'static str {
        match self {
            QueueKind::Direct => "direct",
            QueueKind::Compute => "compute",
        }
    }

    fn list_type(self) -> i32 {
        match self {
            QueueKind::Direct => D3D12_COMMAND_LIST_TYPE_DIRECT,
            QueueKind::Compute => D3D12_COMMAND_LIST_TYPE_COMPUTE,
        }
    }
}

/// One of the game's command lists, timed on the GPU.
#[derive(Clone, Debug, PartialEq)]
pub struct Timed {
    /// The queue, as its `Notice::QueueTimed` named it.
    pub queue: usize,
    /// The list's debug name, where the game gave it one.
    pub list: Option<String>,
    /// Its place in its submission, from 0.
    pub index: usize,
    /// The performance counter at its start and end on the GPU.
    pub start: i64,
    pub end: i64,
    pub gpu_ms: f64,
}

/// What the timer did since the last `service`, for the log.
#[derive(Debug)]
pub enum Notice {
    Hooked {
        module: String,
    },
    HookFailed(GpuTimerError),
    QueueTimed {
        queue: usize,
        kind: QueueKind,
        ordinal: usize,
        name: Option<String>,
    },
    QueuePassedOn {
        name: Option<String>,
        reason: &'static str,
    },
    Stopped,
}

/// How many submissions reached the timer and how many it passed on
/// untimed, with the lists past its room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub submissions: u64,
    pub untimed_submissions: u64,
    pub untimed_lists: u64,
}

static FACTORY_WATCHED: AtomicBool = AtomicBool::new(false);
static CREATE_QUEUE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
/// The game's device, a reference the timer keeps for good.
static DEVICE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static EXECUTE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static INSTALL_TRIED: AtomicBool = AtomicBool::new(false);
static STOPPED: AtomicBool = AtomicBool::new(false);
static STOP_TOLD: AtomicBool = AtomicBool::new(false);
static SUBMISSIONS: AtomicU64 = AtomicU64::new(0);
static UNTIMED_SUBMISSIONS: AtomicU64 = AtomicU64::new(0);
static UNTIMED_LISTS: AtomicU64 = AtomicU64::new(0);
static DIRECT_QUEUES: AtomicUsize = AtomicUsize::new(0);
static COMPUTE_QUEUES: AtomicUsize = AtomicUsize::new(0);

const EMPTY: u8 = 0;
const PENDING: u8 = 1;
const READY: u8 = 2;
const PASSED_ON: u8 = 3;

/// One queue the timer has seen, keyed by the pointer the game calls it
/// through, which it keeps a reference to.
struct Slot {
    queue: AtomicPtr<c_void>,
    state: AtomicU8,
    timer: OnceLock<Mutex<QueueTimer>>,
}

impl Slot {
    const fn new() -> Self {
        Slot {
            queue: AtomicPtr::new(ptr::null_mut()),
            state: AtomicU8::new(EMPTY),
            timer: OnceLock::new(),
        }
    }
}

static SLOTS: [Slot; MOST_QUEUES] = [const { Slot::new() }; MOST_QUEUES];

pub fn counts() -> Counts {
    Counts {
        submissions: SUBMISSIONS.load(Ordering::Relaxed),
        untimed_submissions: UNTIMED_SUBMISSIONS.load(Ordering::Relaxed),
        untimed_lists: UNTIMED_LISTS.load(Ordering::Relaxed),
    }
}

/// Hooks the factory's `CreateQueue`, so the timer learns the game's
/// device from the first queue the game creates. Answers the module the
/// slot pointed into where it hooked it now, none where it was hooked before.
///
/// # Safety
///
/// `factory` is the `ppv` the game passed to `DStorageGetFactory`, which the
/// core answered with success.
pub unsafe fn watch_factory(factory: *mut *mut c_void) -> Result<Option<String>, GpuTimerError> {
    if factory.is_null() {
        return Err(GpuTimerError::NoFactory);
    }
    // SAFETY: the core answered with success, so the pointer holds the factory it made.
    let object = unsafe { factory.read() };
    if object.is_null() || !com::plausible(object) {
        return Err(GpuTimerError::NoFactory);
    }
    if FACTORY_WATCHED.swap(true, Ordering::AcqRel) {
        return Ok(None);
    }
    let vtable = com::vtable_address(object).ok_or(GpuTimerError::NoFactory)?;
    point(
        vtable + CREATE_QUEUE_SLOT * SLOT_BYTES,
        (create_queue as CreateQueue) as usize,
        &CREATE_QUEUE,
        "CreateQueue",
    )
    .map(Some)
}

/// Points the vtable slot at `slot` at `replacement`, after checking it
/// holds an address inside a loaded module, which `original` keeps before
/// the slot changes. Answers the module's name.
fn point(
    slot: usize,
    replacement: usize,
    original: &AtomicPtr<c_void>,
    name: &'static str,
) -> Result<String, GpuTimerError> {
    let mut held = [0; SLOT_BYTES];
    if !process::read_memory(slot, &mut held) {
        return Err(GpuTimerError::Write(name));
    }
    let held = usize::from_le_bytes(held);
    let module = process::module_at(held).ok_or(GpuTimerError::Outside(name))?;
    original.store(ptr::with_exposed_provenance_mut(held), Ordering::Release);
    let mut old = 0;
    // SAFETY: the eight bytes are a vtable slot inside a loaded module, read above.
    let writable = unsafe {
        VirtualProtect(
            ptr::without_provenance(slot),
            SLOT_BYTES,
            PAGE_READWRITE,
            &raw mut old,
        )
    };
    if writable == 0 {
        return Err(GpuTimerError::Protect(name));
    }
    let written = process::write_memory(slot, &replacement.to_le_bytes());
    let mut ignored = 0;
    // SAFETY: puts back the protection read above on the same eight bytes. Where it fails the slot stays writable, which changes nothing it does.
    unsafe {
        VirtualProtect(
            ptr::without_provenance(slot),
            SLOT_BYTES,
            old,
            &raw mut ignored,
        )
    };
    if written {
        Ok(module.name)
    } else {
        Err(GpuTimerError::Write(name))
    }
}

unsafe extern "system" fn create_queue(
    this: *mut c_void,
    desc: *const DStorageQueueDesc,
    riid: *const GUID,
    queue: *mut *mut c_void,
) -> HRESULT {
    guard((), || note_device(desc));
    // SAFETY: the slot held this address, checked to lie in a loaded module and kept before the slot was written.
    let original = unsafe {
        std::mem::transmute::<*mut c_void, CreateQueue>(CREATE_QUEUE.load(Ordering::Acquire))
    };
    // SAFETY: the game's own arguments, handed on as they came.
    unsafe { original(this, desc, riid, queue) }
}

/// Keeps a reference to the device a DirectStorage queue carries, the first
/// time one carries a device.
fn note_device(desc: *const DStorageQueueDesc) {
    if desc.is_null() || !DEVICE.load(Ordering::Acquire).is_null() {
        return;
    }
    // SAFETY: the game passes a DSTORAGE_QUEUE_DESC it keeps alive for the call.
    let device = unsafe { desc.read() }.device;
    if device.is_null() || !com::plausible(device) {
        return;
    }
    if let Some(owned) = com::as_device(device)
        && DEVICE
            .compare_exchange(
                ptr::null_mut(),
                owned.as_ptr(),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    {
        owned.leak();
    }
}

/// Builds the timers of new queues, reads back the finished timings, and
/// answers what happened, all on the caller's thread, never the game's.
pub fn service() -> (Vec<Notice>, Vec<Timed>) {
    let mut notices = Vec::new();
    let mut timed = Vec::new();
    if !STOPPED.load(Ordering::Relaxed) {
        let finished = catch_unwind(AssertUnwindSafe(|| {
            install(&mut notices);
            for (index, slot) in SLOTS.iter().enumerate() {
                serve(index, slot, &mut notices, &mut timed);
            }
        }));
        if finished.is_err() {
            STOPPED.store(true, Ordering::Relaxed);
        }
    }
    if STOPPED.load(Ordering::Relaxed) && !STOP_TOLD.swap(true, Ordering::Relaxed) {
        notices.push(Notice::Stopped);
    }
    (notices, timed)
}

/// Hooks `ExecuteCommandLists` once the game's device is known, through a
/// queue of the timer's own whose vtable every queue of the device shares.
fn install(notices: &mut Vec<Notice>) {
    let device = DEVICE.load(Ordering::Acquire);
    if device.is_null() || INSTALL_TRIED.swap(true, Ordering::AcqRel) {
        return;
    }
    let hooked = com::create_queue(device, D3D12_COMMAND_LIST_TYPE_DIRECT)
        .ok_or(GpuTimerError::Create("command queue"))
        .and_then(|queue| {
            let vtable = com::vtable_address(queue.as_ptr())
                .ok_or(GpuTimerError::Write("ExecuteCommandLists"))?;
            point(
                vtable + EXECUTE_SLOT * SLOT_BYTES,
                (execute_command_lists as ExecuteCommandLists) as usize,
                &EXECUTE,
                "ExecuteCommandLists",
            )
        });
    notices.push(match hooked {
        Ok(module) => Notice::Hooked { module },
        Err(error) => Notice::HookFailed(error),
    });
}

fn serve(index: usize, slot: &Slot, notices: &mut Vec<Notice>, results: &mut Vec<Timed>) {
    match slot.state.load(Ordering::Acquire) {
        PENDING => {
            let Some(queue) = NonNull::new(slot.queue.load(Ordering::Acquire)) else {
                return;
            };
            match QueueTimer::build(index, queue) {
                Ok((timer, notice)) => {
                    if slot.timer.set(Mutex::new(timer)).is_ok() {
                        slot.state.store(READY, Ordering::Release);
                    }
                    notices.push(notice);
                }
                Err(notice) => {
                    slot.state.store(PASSED_ON, Ordering::Release);
                    notices.push(notice);
                }
            }
        }
        READY => {
            if let Some(timer) = slot.timer.get() {
                timer
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .harvest(index, results);
            }
        }
        _ => {}
    }
}

/// The hook on every queue's `ExecuteCommandLists`. It times the
/// submission where it can at once and otherwise hands the game's call on
/// unchanged, never waiting on a fence or a lock.
unsafe extern "system" fn execute_command_lists(
    queue: *mut c_void,
    count: u32,
    lists: *const *mut c_void,
) {
    // SAFETY: the slot held this address, checked to lie in a loaded module and kept before the slot was written.
    let original = unsafe {
        std::mem::transmute::<*mut c_void, ExecuteCommandLists>(EXECUTE.load(Ordering::Acquire))
    };
    let prepared = if STOPPED.load(Ordering::Relaxed) {
        None
    } else {
        catch_unwind(AssertUnwindSafe(|| prepare(queue, count, lists))).unwrap_or_else(|_| {
            STOPPED.store(true, Ordering::Relaxed);
            None
        })
    };
    match prepared {
        Some(submission) => {
            // SAFETY: the game's queue, handed its own lists with the timer's stamp lists between them, all closed and of the queue's own device and kind.
            unsafe { original(queue, submission.count, submission.lists.as_ptr()) };
            if catch_unwind(AssertUnwindSafe(|| {
                com::signal(queue, submission.fence, submission.value)
            }))
            .is_err()
            {
                STOPPED.store(true, Ordering::Relaxed);
            }
        }
        // SAFETY: the game's own arguments, handed on as they came.
        None => unsafe { original(queue, count, lists) },
    }
}

/// What the hook hands the queue in place of the game's lists, and the
/// fence value that marks it done.
struct Submission {
    lists: Vec<*mut c_void>,
    count: u32,
    fence: *mut c_void,
    value: u64,
}

fn prepare(queue: *mut c_void, count: u32, lists: *const *mut c_void) -> Option<Submission> {
    let queue = NonNull::new(queue)?;
    if lists.is_null() || count == 0 {
        return None;
    }
    let slot = slot_of(queue)?;
    match slot.state.load(Ordering::Acquire) {
        READY => {}
        PASSED_ON => return None,
        _ => {
            SUBMISSIONS.fetch_add(1, Ordering::Relaxed);
            UNTIMED_SUBMISSIONS.fetch_add(1, Ordering::Relaxed);
            return None;
        }
    }
    SUBMISSIONS.fetch_add(1, Ordering::Relaxed);
    let submission = slot.timer.get().and_then(|timer| {
        let mut timer = timer.try_lock().ok()?;
        // SAFETY: the game passes `count` command lists at `lists`, as ExecuteCommandLists documents, alive for the call.
        let game = unsafe { std::slice::from_raw_parts(lists, usize::try_from(count).ok()?) };
        timer.record(game)
    });
    if submission.is_none() {
        UNTIMED_SUBMISSIONS.fetch_add(1, Ordering::Relaxed);
    }
    submission
}

/// The slot of `queue`, taking an empty one for a queue seen the first time.
fn slot_of(queue: NonNull<c_void>) -> Option<&'static Slot> {
    let key = queue.as_ptr();
    if let Some(slot) = SLOTS
        .iter()
        .find(|slot| slot.queue.load(Ordering::Acquire) == key)
    {
        return Some(slot);
    }
    let slot = SLOTS.iter().find(|slot| {
        slot.queue
            .compare_exchange(ptr::null_mut(), key, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    })?;
    // the slot keeps the queue alive for as long as its timer may use it
    Owned::add_ref(queue).leak();
    slot.state.store(PENDING, Ordering::Release);
    Some(slot)
}

/// A submission's stamps in flight, and the lists and allocator they used.
struct Entry {
    allocator: Owned,
    lists: Vec<Owned>,
    names: Vec<Option<String>>,
    timed: usize,
    value: u64,
    busy: bool,
}

/// The readback buffer, mapped for good.
struct Stamps(NonNull<u64>);

// SAFETY: the buffer stays mapped for the timer's whole life and is read only under its queue timer's lock.
unsafe impl Send for Stamps {}

impl Stamps {
    const LEN: usize = ENTRIES * MOST_STAMPS;

    fn read(&self, index: usize) -> Option<u64> {
        if index >= Self::LEN {
            return None;
        }
        // SAFETY: the index lies inside the buffer, checked above.
        let at = unsafe { self.0.as_ptr().add(index) };
        // SAFETY: the GPU finished writing the stamp before the fence the caller waited for, and the buffer stays mapped.
        Some(unsafe { at.read_volatile() })
    }
}

/// One queue's timer: its query heap, readback buffer and fence, and the
/// stamp lists it places between the game's.
struct QueueTimer {
    queue: Owned,
    device: Owned,
    kind: QueueKind,
    heap: Owned,
    readback: Owned,
    stamps: Stamps,
    fence: Owned,
    frequency: u64,
    counter_frequency: i64,
    calibration: com::Calibration,
    calibrated: Instant,
    maker: Owned,
    entries: Vec<Entry>,
    next: usize,
    oldest: usize,
    next_value: u64,
    free_lists: Vec<Owned>,
    made_lists: usize,
}

impl QueueTimer {
    fn build(index: usize, queue: NonNull<c_void>) -> Result<(QueueTimer, Notice), Notice> {
        let name = com::name(queue.as_ptr());
        let passed = |reason| Notice::QueuePassedOn {
            name: name.clone(),
            reason,
        };
        let kind = match com::queue_desc(queue.as_ptr()).kind {
            D3D12_COMMAND_LIST_TYPE_DIRECT => QueueKind::Direct,
            D3D12_COMMAND_LIST_TYPE_COMPUTE => QueueKind::Compute,
            _ => return Err(passed("it is a copy or video queue")),
        };
        let frequency = com::timestamp_frequency(queue.as_ptr())
            .ok_or_else(|| passed("its timestamp frequency could not be read"))?;
        let calibration = com::clock_calibration(queue.as_ptr())
            .ok_or_else(|| passed("its clock could not be read against the performance counter"))?;
        let counter_frequency = clock::performance_frequency()
            .ok_or_else(|| passed("the performance counter's frequency could not be read"))?;
        let unmade = || passed("its device could not make the timer's objects");
        let device = com::device_of(queue.as_ptr()).ok_or_else(unmade)?;
        let stamps = u32::try_from(Stamps::LEN).ok().ok_or_else(unmade)?;
        let heap = com::create_timestamp_heap(device.as_ptr(), stamps).ok_or_else(unmade)?;
        let bytes = Stamps::LEN * size_of::<u64>();
        let readback = u64::try_from(bytes)
            .ok()
            .and_then(|bytes| com::create_readback(device.as_ptr(), bytes))
            .ok_or_else(unmade)?;
        let mapped = com::map(readback.as_ptr(), bytes).ok_or_else(unmade)?;
        let fence = com::create_fence(device.as_ptr()).ok_or_else(unmade)?;
        let maker = com::create_allocator(device.as_ptr(), kind.list_type()).ok_or_else(unmade)?;
        let mut entries = Vec::with_capacity(ENTRIES);
        for _ in 0..ENTRIES {
            entries.push(Entry {
                allocator: com::create_allocator(device.as_ptr(), kind.list_type())
                    .ok_or_else(unmade)?,
                lists: Vec::new(),
                names: Vec::new(),
                timed: 0,
                value: 0,
                busy: false,
            });
        }
        let mut timer = QueueTimer {
            queue: Owned::add_ref(queue),
            device,
            kind,
            heap,
            readback,
            stamps: Stamps(mapped),
            fence,
            frequency,
            counter_frequency,
            calibration,
            calibrated: Instant::now(),
            maker,
            entries,
            next: 0,
            oldest: 0,
            next_value: 0,
            free_lists: Vec::new(),
            made_lists: 0,
        };
        timer.top_up_lists();
        if timer.free_lists.is_empty() {
            return Err(unmade());
        }
        let ordinal = match kind {
            QueueKind::Direct => &DIRECT_QUEUES,
            QueueKind::Compute => &COMPUTE_QUEUES,
        }
        .fetch_add(1, Ordering::Relaxed);
        let notice = Notice::QueueTimed {
            queue: index,
            kind,
            ordinal,
            name,
        };
        Ok((timer, notice))
    }

    /// Makes stamp lists while the free ones run low, up to the most.
    fn top_up_lists(&mut self) {
        if self.free_lists.len() >= FIRST_LISTS / 2 {
            return;
        }
        let wanted = (FIRST_LISTS - self.free_lists.len()).min(MOST_LISTS - self.made_lists);
        for _ in 0..wanted {
            match com::create_list(
                self.device.as_ptr(),
                self.kind.list_type(),
                self.maker.as_ptr(),
            ) {
                Some(list) => {
                    self.free_lists.push(list);
                    self.made_lists += 1;
                }
                None => break,
            }
        }
        com::reset_allocator(self.maker.as_ptr());
    }

    /// Records the stamps for one submission of `game` lists and answers
    /// what the queue is handed, or none where the timer has no room.
    fn record(&mut self, game: &[*mut c_void]) -> Option<Submission> {
        let index = self.next;
        let entry = self.entries.get_mut(index)?;
        if entry.busy {
            return None;
        }
        let room = (game.len() + 1).min(MOST_STAMPS).min(self.free_lists.len());
        let timed = plan::timed_count(game.len(), room);
        if timed == 0 {
            return None;
        }
        let first = u32::try_from(index * MOST_STAMPS).ok()?;
        let resolve = com::Resolve {
            first,
            count: u32::try_from(timed + 1).ok()?,
            buffer: self.readback.as_ptr(),
            offset: u64::from(first) * 8,
        };
        entry.lists.clear();
        entry.names.clear();
        for stamp in 0..=timed {
            let list = self.free_lists.pop()?;
            let recorded = com::record_stamp(
                list.as_ptr(),
                entry.allocator.as_ptr(),
                self.heap.as_ptr(),
                first + u32::try_from(stamp).ok()?,
                (stamp == timed).then_some(resolve),
            );
            entry.lists.push(list);
            if !recorded {
                self.free_lists.append(&mut entry.lists);
                return None;
            }
        }
        let stamp_lists: Vec<*mut c_void> = entry.lists.iter().map(Owned::as_ptr).collect();
        let lists = plan::interleave(game, &stamp_lists);
        let count = u32::try_from(lists.len()).ok()?;
        entry
            .names
            .extend(game.iter().take(timed).map(|&list| com::name(list)));
        self.next_value += 1;
        entry.value = self.next_value;
        entry.timed = timed;
        entry.busy = true;
        self.next = (index + 1) % ENTRIES;
        UNTIMED_LISTS.fetch_add(
            u64::try_from(game.len() - timed).unwrap_or(u64::MAX),
            Ordering::Relaxed,
        );
        Some(Submission {
            lists,
            count,
            fence: self.fence.as_ptr(),
            value: entry.value,
        })
    }

    /// Reads back every submission the GPU has finished, oldest first, and
    /// frees its lists and allocator for the next.
    fn harvest(&mut self, queue: usize, timed: &mut Vec<Timed>) {
        if self.calibrated.elapsed() >= CALIBRATION_PERIOD
            && let Some(calibration) = com::clock_calibration(self.queue.as_ptr())
        {
            self.calibration = calibration;
            self.calibrated = Instant::now();
        }
        let done = com::completed(self.fence.as_ptr());
        for _ in 0..ENTRIES {
            let index = self.oldest;
            let Some(entry) = self.entries.get_mut(index) else {
                break;
            };
            if !entry.busy || entry.value > done {
                break;
            }
            let first = index * MOST_STAMPS;
            let stamps: Vec<u64> = (0..=entry.timed)
                .filter_map(|stamp| self.stamps.read(first + stamp))
                .collect();
            for (list, pair) in stamps.windows(2).enumerate() {
                let (Some(&start), Some(&end)) = (pair.first(), pair.get(1)) else {
                    continue;
                };
                let at = |stamp| {
                    plan::counter_at(
                        stamp,
                        self.calibration,
                        self.frequency,
                        self.counter_frequency,
                    )
                };
                if let (Some(gpu_ms), Some(start), Some(end)) = (
                    plan::milliseconds(start, end, self.frequency),
                    at(start),
                    at(end),
                ) {
                    timed.push(Timed {
                        queue,
                        list: entry.names.get(list).cloned().flatten(),
                        index: list,
                        start,
                        end,
                        gpu_ms,
                    });
                }
            }
            self.free_lists.append(&mut entry.lists);
            com::reset_allocator(entry.allocator.as_ptr());
            entry.busy = false;
            self.oldest = (index + 1) % ENTRIES;
        }
        self.top_up_lists();
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use acevo_sys::d3d12::{
        CreateDevice, D3D_FEATURE_LEVEL_11_0, ID3d12CommandQueueVtbl, ID3d12ObjectVtbl,
        IID_ID3D12_DEVICE,
    };
    use acevo_sys::dstorage::{IDStorageFactoryVtbl, IID_IDSTORAGE_FACTORY, IID_IDSTORAGE_QUEUE};
    use acevo_sys::win32::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};

    use super::*;
    use crate::dstorage::Core;

    type RawEntry = unsafe extern "system" fn() -> isize;

    fn device() -> Owned {
        let name: Vec<u16> = "d3d12.dll".encode_utf16().chain(Some(0)).collect();
        // SAFETY: the name is a NUL terminated wide string that outlives the call.
        let module =
            unsafe { LoadLibraryExW(name.as_ptr(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        assert!(!module.is_null(), "d3d12.dll loads");
        // SAFETY: the module is loaded, and the name is NUL terminated.
        let create = unsafe { GetProcAddress(module, c"D3D12CreateDevice".as_ptr().cast()) }
            .expect("d3d12.dll exports D3D12CreateDevice");
        // SAFETY: D3D12CreateDevice has the signature d3d12.h gives it.
        let create = unsafe { std::mem::transmute::<RawEntry, CreateDevice>(create) };
        let mut device = ptr::null_mut();
        // SAFETY: the id and the out pointer outlive the call, and a null adapter asks for the default one.
        let result = unsafe {
            create(
                ptr::null_mut(),
                D3D_FEATURE_LEVEL_11_0,
                &IID_ID3D12_DEVICE,
                &raw mut device,
            )
        };
        assert!(result >= 0, "D3D12CreateDevice answered {result:#010X}");
        Owned::from_out(device).unwrap()
    }

    fn set_name(object: *mut c_void, name: &str) {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: the object is a live Direct3D 12 object.
        let vtbl = unsafe { com::vtbl::<ID3d12ObjectVtbl>(object) };
        // SAFETY: the name is NUL terminated and outlives the call.
        assert!(unsafe { (vtbl.set_name)(object, wide.as_ptr()) } >= 0);
    }

    fn execute(queue: *mut c_void, list: *mut c_void) {
        // SAFETY: the queue is a live ID3D12CommandQueue.
        let vtbl = unsafe { com::vtbl::<ID3d12CommandQueueVtbl>(queue) };
        // SAFETY: one closed list of the queue's own device and kind, which outlives the call.
        unsafe { (vtbl.execute_command_lists)(queue, 1, &raw const list) };
    }

    #[test]
    #[ignore = "needs a Direct3D 12 GPU and the game's dstoragecore.dll through ACEVO_GAME_DIR, run by hand with --ignored"]
    fn times_a_named_command_list_on_a_real_gpu() {
        let game =
            std::env::var_os("ACEVO_GAME_DIR").expect("ACEVO_GAME_DIR names the game folder");
        let core = Core::load(Path::new(&game)).unwrap();
        let mut factory = ptr::null_mut();
        // SAFETY: the id and the out pointer outlive the call.
        assert!(unsafe { core.get_factory(&IID_IDSTORAGE_FACTORY, &raw mut factory) } >= 0);
        // SAFETY: the core answered with success, so the pointer holds its factory.
        let watched = unsafe { watch_factory(&raw mut factory) }.unwrap();
        assert_eq!(watched.as_deref(), Some("dstoragecore.dll"));

        let device = device();
        let desc = DStorageQueueDesc {
            source_type: 1,
            // DSTORAGE_MIN_QUEUE_CAPACITY
            capacity: 128,
            priority: 0,
            name: c"timer test".as_ptr(),
            device: device.as_ptr(),
        };
        // SAFETY: the factory is a live IDStorageFactory.
        let vtbl = unsafe { com::vtbl::<IDStorageFactoryVtbl>(factory) };
        let mut storage_queue = ptr::null_mut();
        // SAFETY: the description, the id and the out pointer outlive the call, which goes through the hooked slot.
        let created = unsafe {
            (vtbl.create_queue)(
                factory,
                &raw const desc,
                &IID_IDSTORAGE_QUEUE,
                &raw mut storage_queue,
            )
        };
        assert!(
            created >= 0,
            "DirectStorage CreateQueue answered {created:#010X}, so the queue's layout or its id is off"
        );
        assert!(
            !DEVICE.load(Ordering::Acquire).is_null(),
            "the hook kept the device"
        );

        let (notices, _) = service();
        assert!(
            notices
                .iter()
                .any(|notice| matches!(notice, Notice::Hooked { .. }))
        );

        let queue = com::create_queue(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
        set_name(queue.as_ptr(), "timer test queue");
        let allocator =
            com::create_allocator(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
        let list = com::create_list(
            device.as_ptr(),
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            allocator.as_ptr(),
        )
        .unwrap();
        set_name(list.as_ptr(), "timer test list");

        execute(queue.as_ptr(), list.as_ptr());
        let (notices, _) = service();
        assert!(notices.iter().any(|notice| matches!(
            notice,
            Notice::QueueTimed { name: Some(name), kind: QueueKind::Direct, .. } if name == "timer test queue"
        )));

        for _ in 0..5 {
            execute(queue.as_ptr(), list.as_ptr());
        }
        // the GPU finishes the five in well under a second
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut timed = Vec::new();
        while timed.len() < 5 && Instant::now() < deadline {
            timed.extend(service().1);
            std::thread::yield_now();
        }
        assert_eq!(timed.len(), 5);
        for one in &timed {
            assert_eq!(one.list.as_deref(), Some("timer test list"));
            assert_eq!(one.index, 0);
            assert!(one.end >= one.start);
            assert!(one.gpu_ms >= 0.0 && one.gpu_ms < 100.0);
        }
        let now = clock::performance_counter().unwrap();
        let frequency = clock::performance_frequency().unwrap();
        assert!(
            timed
                .iter()
                .all(|one| (now - one.start).abs() < frequency * 5),
            "the stamps land on the performance counter within 5 s of now"
        );
        let counts = counts();
        assert_eq!(counts.submissions, 6);
        assert_eq!(counts.untimed_submissions, 1);
        assert_eq!(counts.untimed_lists, 0);
    }
}
