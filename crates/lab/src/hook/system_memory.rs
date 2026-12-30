//! Hears of each block of system memory anything in the game's process takes
//! through Direct3D 12, a heap or a resource with one of its own, and of the
//! moment it is given back. Every device shares one table of calls, so one of
//! the mod's own is enough to find it, and the game's calls go on unchanged.

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};

use engine::com::{self, Owned};
use engine::guard::guard;
use engine::import_calls::exported;
use engine::sys::d3d12::memory::{
    CREATE_COMMITTED_RESOURCE_SLOT, CREATE_COMMITTED_RESOURCE1_SLOT,
    CREATE_COMMITTED_RESOURCE2_SLOT, CREATE_COMMITTED_RESOURCE3_SLOT, CREATE_HEAP_SLOT,
    CREATE_HEAP1_SLOT, CreateCommittedResource, CreateCommittedResource1, CreateCommittedResource3,
    CreateHeap, CreateHeap1, D3D12_HEAP_TYPE_CUSTOM, D3D12_MEMORY_POOL_L0, IID_ID3D12_DEVICE4,
    IID_ID3D12_DEVICE8, IID_ID3D12_DEVICE10,
};
use engine::sys::d3d12::{
    CreateDevice, D3D_FEATURE_LEVEL_11_0, D3D12_HEAP_TYPE_READBACK, D3D12_HEAP_TYPE_UPLOAD,
    D3D12_RESOURCE_DIMENSION_BUFFER, D3d12HeapDesc, D3d12HeapProperties, D3d12ResourceDesc,
    ID3d12ObjectVtbl, IID_ID3D12_DEVICE,
};
use engine::sys::dxgi::IUnknownVtbl;
use engine::sys::win32::{GUID, HRESULT, RtlCaptureStackBackTrace};

use super::vtable_slot::{SLOT_BYTES, SlotError, point};

/// How many of the calls that led to a block are kept.
pub const CALLERS: usize = 12;

/// The key the mod's own object lies under in each block it hears of.
const WATCHER: GUID = GUID::from_u128(0x1b1f_8f3c_5d0e_4c53_9a56_7f6f_2c8b_9e41);
/// `IUnknown`, the one interface the mod's own object has.
const IID_IUNKNOWN: GUID = GUID::from_u128(0x0000_0000_0000_0000_c000_0000_0000_0046);
const E_NOINTERFACE: HRESULT = 0x8000_4002_u32.cast_signed();

/// What the memory is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The processor writes it and the card reads.
    Upload,
    /// The card writes it and the processor reads.
    Readback,
    /// Whoever took it said by itself that it is the system's.
    Custom,
}

/// A block of system memory somebody just took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    /// Its own number, from 1.
    pub number: u32,
    pub kind: Kind,
    /// Whether it is a heap others are placed in, or one resource's own.
    pub heap: bool,
    /// None for a texture, whose size only the driver knows.
    pub bytes: Option<u64>,
    /// The calls that led to it, the last first, 0 behind the last known.
    pub callers: [usize; CALLERS],
}

/// Who hears of it, on whatever thread takes or gives back, so each answers
/// at once.
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub taken: fn(Taken),
    /// The block of this number is given back.
    pub gone: fn(u32),
}

/// Why nothing is heard, or not all.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("Direct3D is not there yet")]
    NoDirect3D,
    #[error("Direct3D made no device, it answered {0:#010X}")]
    NoDevice(HRESULT),
    #[error("the device has no table of calls")]
    NoTable,
    #[error("the system memory is already listened to")]
    AlreadyInstalled,
    #[error(transparent)]
    Slot(#[from] SlotError),
}

static LISTENER: OnceLock<Listener> = OnceLock::new();
static NUMBERS: AtomicU32 = AtomicU32::new(1);

static COMMITTED: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static HEAP: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static COMMITTED1: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static HEAP1: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static COMMITTED2: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static COMMITTED3: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

thread_local! {
    /// Whether this thread is inside one of the calls, since Direct3D may
    /// take one through another.
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

/// Tells `listener` of each block from here on, by the device of the first
/// card. Answers how many of the six calls are listened to.
pub fn install(listener: Listener) -> Result<usize, InstallError> {
    let device = first_card()?;
    listen_on(&device, listener)
}

/// The device of the first card, the game's own where it has made one.
fn first_card() -> Result<Owned, InstallError> {
    let create = exported("d3d12.dll", c"D3D12CreateDevice").ok_or(InstallError::NoDirect3D)?;
    // SAFETY: D3D12CreateDevice has the signature d3d12.h gives it.
    let create = unsafe { std::mem::transmute::<*mut c_void, CreateDevice>(create) };
    let mut device = ptr::null_mut();
    // SAFETY: the id and the out pointer outlive the call, and a null adapter asks for the first card.
    let result = unsafe {
        create(
            ptr::null_mut(),
            D3D_FEATURE_LEVEL_11_0,
            &IID_ID3D12_DEVICE,
            &raw mut device,
        )
    };
    Owned::from_out(device)
        .filter(|_| result >= 0)
        .ok_or(InstallError::NoDevice(result))
}

/// As `install`, by a device already there.
fn listen_on(device: &Owned, listener: Listener) -> Result<usize, InstallError> {
    if LISTENER.set(listener).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let committed: CreateCommittedResource = on_committed;
    let heap: CreateHeap = on_heap;
    let committed1: CreateCommittedResource1 = on_committed1;
    let heap1: CreateHeap1 = on_heap1;
    let committed2: CreateCommittedResource1 = on_committed2;
    let committed3: CreateCommittedResource3 = on_committed3;
    let calls = [
        (
            IID_ID3D12_DEVICE,
            CREATE_COMMITTED_RESOURCE_SLOT,
            committed as usize,
            &COMMITTED,
            "CreateCommittedResource",
        ),
        (
            IID_ID3D12_DEVICE,
            CREATE_HEAP_SLOT,
            heap as usize,
            &HEAP,
            "CreateHeap",
        ),
        (
            IID_ID3D12_DEVICE4,
            CREATE_COMMITTED_RESOURCE1_SLOT,
            committed1 as usize,
            &COMMITTED1,
            "CreateCommittedResource1",
        ),
        (
            IID_ID3D12_DEVICE4,
            CREATE_HEAP1_SLOT,
            heap1 as usize,
            &HEAP1,
            "CreateHeap1",
        ),
        (
            IID_ID3D12_DEVICE8,
            CREATE_COMMITTED_RESOURCE2_SLOT,
            committed2 as usize,
            &COMMITTED2,
            "CreateCommittedResource2",
        ),
        (
            IID_ID3D12_DEVICE10,
            CREATE_COMMITTED_RESOURCE3_SLOT,
            committed3 as usize,
            &COMMITTED3,
            "CreateCommittedResource3",
        ),
    ];
    let mut heard = 0;
    for (iid, slot, ours, original, name) in calls {
        // an older Direct3D has no such call, so nobody makes it
        let Some(device) = com::query(device.as_ptr(), &iid) else {
            continue;
        };
        let table = com::vtable_address(device.as_ptr()).ok_or(InstallError::NoTable)?;
        point(table + slot * SLOT_BYTES, ours, original, name)?;
        heard += 1;
    }
    Ok(heard)
}

/// Makes the game's `call` and tells of the block it leaves in `made`, by
/// what `about` says it is. A call inside another tells nothing.
fn hear(
    made: *mut *mut c_void,
    about: impl FnOnce() -> Option<(Kind, bool, Option<u64>)>,
    call: impl FnOnce() -> HRESULT,
) -> HRESULT {
    let outermost = INSIDE.try_with(|inside| !inside.replace(true)) == Ok(true);
    let result = call();
    if outermost {
        guard((), || {
            if result >= 0
                && let Some(block) = about()
            {
                tell(made, block);
            }
        });
        // the thread may be on its way out, and then nothing comes after this
        INSIDE.try_with(|inside| inside.set(false)).unwrap_or(());
    }
    result
}

fn tell(made: *mut *mut c_void, (kind, heap, bytes): (Kind, bool, Option<u64>)) {
    let Some(listener) = LISTENER.get() else {
        return;
    };
    if made.is_null() {
        return;
    }
    // SAFETY: the call answered with success, so the pointer holds what it made, or nothing where only a test of the arguments was asked for.
    let object = unsafe { made.read() };
    if object.is_null() {
        return;
    }
    let number = NUMBERS.fetch_add(1, Ordering::Relaxed);
    (listener.taken)(Taken {
        number,
        kind,
        heap,
        bytes,
        callers: callers(),
    });
    watch(object, number);
}

/// The return addresses above the hook, the game's own call among them.
fn callers() -> [usize; CALLERS] {
    let mut frames = [ptr::null_mut::<c_void>(); CALLERS];
    let most = u32::try_from(CALLERS).unwrap_or(0);
    // SAFETY: the buffer holds CALLERS pointers, the call writes no more than it is asked for, and the hash is optional.
    unsafe { RtlCaptureStackBackTrace(1, most, frames.as_mut_ptr(), ptr::null_mut()) };
    frames.map(<*mut c_void>::addr)
}

/// What the properties say of a block, none for one on the card.
fn kind_of(heap: *const D3d12HeapProperties) -> Option<Kind> {
    if heap.is_null() {
        return None;
    }
    // SAFETY: the caller hands the call its heap properties, which it keeps alive for it.
    let D3d12HeapProperties {
        kind,
        memory_pool_preference,
        ..
    } = unsafe { heap.read() };
    match kind {
        D3D12_HEAP_TYPE_UPLOAD => Some(Kind::Upload),
        D3D12_HEAP_TYPE_READBACK => Some(Kind::Readback),
        D3D12_HEAP_TYPE_CUSTOM if memory_pool_preference == D3D12_MEMORY_POOL_L0 => {
            Some(Kind::Custom)
        }
        _ => None,
    }
}

fn about_resource(
    heap: *const D3d12HeapProperties,
    desc: *const D3d12ResourceDesc,
) -> Option<(Kind, bool, Option<u64>)> {
    let kind = kind_of(heap)?;
    if desc.is_null() {
        return None;
    }
    // SAFETY: the caller hands the call its description, which it keeps alive for it. The longer one of the newer calls starts the same way.
    let desc = unsafe { desc.read() };
    let bytes = (desc.dimension == D3D12_RESOURCE_DIMENSION_BUFFER).then_some(desc.width);
    Some((kind, false, bytes))
}

fn about_heap(desc: *const D3d12HeapDesc) -> Option<(Kind, bool, Option<u64>)> {
    if desc.is_null() {
        return None;
    }
    // SAFETY: the caller hands the call its description, which it keeps alive for it.
    let desc = unsafe { desc.read() };
    Some((kind_of(&raw const desc.properties)?, true, Some(desc.bytes)))
}

unsafe extern "system" fn on_committed(
    this: *mut c_void,
    heap: *const D3d12HeapProperties,
    heap_flags: u32,
    desc: *const D3d12ResourceDesc,
    initial_state: i32,
    clear_value: *const c_void,
    riid: *const GUID,
    resource: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the slot held this address, checked to lie in a loaded module and kept before the slot was written.
    let original = unsafe {
        std::mem::transmute::<*mut c_void, CreateCommittedResource>(
            COMMITTED.load(Ordering::Acquire),
        )
    };
    hear(
        resource,
        || about_resource(heap, desc),
        // SAFETY: the caller's own arguments, handed on as they came.
        || unsafe {
            original(
                this,
                heap,
                heap_flags,
                desc,
                initial_state,
                clear_value,
                riid,
                resource,
            )
        },
    )
}

unsafe extern "system" fn on_heap(
    this: *mut c_void,
    desc: *const D3d12HeapDesc,
    riid: *const GUID,
    heap: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the slot held this address, checked to lie in a loaded module and kept before the slot was written.
    let original =
        unsafe { std::mem::transmute::<*mut c_void, CreateHeap>(HEAP.load(Ordering::Acquire)) };
    hear(
        heap,
        || about_heap(desc),
        // SAFETY: the caller's own arguments, handed on as they came.
        || unsafe { original(this, desc, riid, heap) },
    )
}

unsafe extern "system" fn on_committed1(
    this: *mut c_void,
    heap: *const D3d12HeapProperties,
    heap_flags: u32,
    desc: *const D3d12ResourceDesc,
    initial_state: i32,
    clear_value: *const c_void,
    session: *mut c_void,
    riid: *const GUID,
    resource: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the slot held this address, checked to lie in a loaded module and kept before the slot was written.
    let original = unsafe {
        std::mem::transmute::<*mut c_void, CreateCommittedResource1>(
            COMMITTED1.load(Ordering::Acquire),
        )
    };
    hear(
        resource,
        || about_resource(heap, desc),
        // SAFETY: the caller's own arguments, handed on as they came.
        || unsafe {
            original(
                this,
                heap,
                heap_flags,
                desc,
                initial_state,
                clear_value,
                session,
                riid,
                resource,
            )
        },
    )
}

unsafe extern "system" fn on_heap1(
    this: *mut c_void,
    desc: *const D3d12HeapDesc,
    session: *mut c_void,
    riid: *const GUID,
    heap: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the slot held this address, checked to lie in a loaded module and kept before the slot was written.
    let original =
        unsafe { std::mem::transmute::<*mut c_void, CreateHeap1>(HEAP1.load(Ordering::Acquire)) };
    hear(
        heap,
        || about_heap(desc),
        // SAFETY: the caller's own arguments, handed on as they came.
        || unsafe { original(this, desc, session, riid, heap) },
    )
}

unsafe extern "system" fn on_committed2(
    this: *mut c_void,
    heap: *const D3d12HeapProperties,
    heap_flags: u32,
    desc: *const D3d12ResourceDesc,
    initial_state: i32,
    clear_value: *const c_void,
    session: *mut c_void,
    riid: *const GUID,
    resource: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the slot held this address, checked to lie in a loaded module and kept before the slot was written.
    let original = unsafe {
        std::mem::transmute::<*mut c_void, CreateCommittedResource1>(
            COMMITTED2.load(Ordering::Acquire),
        )
    };
    hear(
        resource,
        || about_resource(heap, desc),
        // SAFETY: the caller's own arguments, handed on as they came.
        || unsafe {
            original(
                this,
                heap,
                heap_flags,
                desc,
                initial_state,
                clear_value,
                session,
                riid,
                resource,
            )
        },
    )
}

unsafe extern "system" fn on_committed3(
    this: *mut c_void,
    heap: *const D3d12HeapProperties,
    heap_flags: u32,
    desc: *const D3d12ResourceDesc,
    initial_layout: i32,
    clear_value: *const c_void,
    session: *mut c_void,
    castable_formats: u32,
    formats: *const u32,
    riid: *const GUID,
    resource: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the slot held this address, checked to lie in a loaded module and kept before the slot was written.
    let original = unsafe {
        std::mem::transmute::<*mut c_void, CreateCommittedResource3>(
            COMMITTED3.load(Ordering::Acquire),
        )
    };
    hear(
        resource,
        || about_resource(heap, desc),
        // SAFETY: the caller's own arguments, handed on as they came.
        || unsafe {
            original(
                this,
                heap,
                heap_flags,
                desc,
                initial_layout,
                clear_value,
                session,
                castable_formats,
                formats,
                riid,
                resource,
            )
        },
    )
}

/// An object of the mod's own that a block holds, so that it is let go of as
/// the block ends.
#[repr(C)]
struct Watcher {
    vtbl: *const IUnknownVtbl,
    references: AtomicU32,
    number: u32,
}

static WATCHER_VTBL: IUnknownVtbl = IUnknownVtbl {
    query_interface: watcher_query,
    add_ref: watcher_add_ref,
    release: watcher_release,
};

/// Leaves a watcher with `object`, a live heap or resource.
fn watch(object: *mut c_void, number: u32) {
    let watcher: *mut c_void = Box::into_raw(Box::new(Watcher {
        vtbl: &raw const WATCHER_VTBL,
        references: AtomicU32::new(1),
        number,
    }))
    .cast();
    // SAFETY: the object is live, and heaps and resources both start with ID3D12Object's entries.
    let vtbl = unsafe { com::vtbl::<ID3d12ObjectVtbl>(object) };
    // SAFETY: the key and the watcher outlive the call, which takes a reference of its own.
    unsafe { (vtbl.set_private_data_interface)(object, &WATCHER, watcher) };
    // SAFETY: gives back the reference made above, so the block's own is the last.
    unsafe { watcher_release(watcher) };
}

unsafe extern "system" fn watcher_query(
    this: *mut c_void,
    riid: *const GUID,
    object: *mut *mut c_void,
) -> HRESULT {
    if riid.is_null() || object.is_null() {
        return E_NOINTERFACE;
    }
    // SAFETY: COM's caller hands an id it keeps alive for the call.
    let GUID {
        data1,
        data2,
        data3,
        data4,
    } = unsafe { riid.read() };
    let known = data1 == IID_IUNKNOWN.data1
        && data2 == IID_IUNKNOWN.data2
        && data3 == IID_IUNKNOWN.data3
        && data4 == IID_IUNKNOWN.data4;
    // SAFETY: COM's caller hands a place for the answer.
    unsafe { object.write(if known { this } else { ptr::null_mut() }) };
    if !known {
        return E_NOINTERFACE;
    }
    // SAFETY: the object is the live watcher the call came through.
    unsafe { watcher_add_ref(this) };
    0
}

unsafe extern "system" fn watcher_add_ref(this: *mut c_void) -> u32 {
    // SAFETY: the object is a live watcher, held by whoever calls.
    let watcher = unsafe { &*this.cast::<Watcher>() };
    watcher
        .references
        .fetch_add(1, Ordering::Relaxed)
        .wrapping_add(1)
}

unsafe extern "system" fn watcher_release(this: *mut c_void) -> u32 {
    let watcher = this.cast::<Watcher>();
    // SAFETY: the object is a live watcher, held by whoever calls.
    let left = unsafe { &(*watcher).references }
        .fetch_sub(1, Ordering::AcqRel)
        .wrapping_sub(1);
    if left == 0 {
        // SAFETY: that was the last reference, and the watcher came from a box.
        let watcher = unsafe { Box::from_raw(watcher) };
        guard((), || {
            if let Some(listener) = LISTENER.get() {
                (listener.gone)(watcher.number);
            }
        });
    }
    left
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use engine::software_gpu;

    use super::*;

    // each thread's own, since other tests take memory at the same time
    thread_local! {
        static TAKEN: RefCell<Vec<Taken>> = const { RefCell::new(Vec::new()) };
        static GONE: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    }

    fn taken() -> Vec<Taken> {
        TAKEN.take()
    }

    fn gone() -> Vec<u32> {
        GONE.with_borrow(Clone::clone)
    }

    #[test]
    fn system_memory_is_heard_of_as_it_is_taken_and_given_back() {
        let device = software_gpu::device().unwrap();
        let listener = Listener {
            taken: |block| TAKEN.with_borrow_mut(|taken| taken.push(block)),
            gone: |number| GONE.with_borrow_mut(|gone| gone.push(number)),
        };
        // every Windows the tests run on has the newest of the calls
        assert_eq!(listen_on(&device, listener).unwrap(), 6);
        assert!(matches!(
            listen_on(&device, listener),
            Err(InstallError::AlreadyInstalled)
        ));

        // memory on the card is none of the system's
        let card = com::create_card_buffer(device.as_ptr(), 1 << 20).unwrap();
        let tiles = com::create_texture_memory(device.as_ptr(), 1 << 20).unwrap();
        assert_eq!(taken(), []);
        drop((card, tiles));

        let upload = com::create_upload(device.as_ptr(), 3 << 20).unwrap();
        let readback = com::create_readback(device.as_ptr(), 5 << 20).unwrap();
        let heard = taken();
        let told: Vec<_> = heard
            .iter()
            .map(|block| (block.kind, block.heap, block.bytes))
            .collect();
        assert_eq!(
            told,
            [
                (Kind::Upload, false, Some(3 << 20)),
                (Kind::Readback, false, Some(5 << 20)),
            ]
        );
        assert!(heard.iter().all(|block| block.callers[0] != 0));
        assert_eq!(gone(), []);
        drop(readback);
        assert_eq!(gone(), [heard[1].number]);
        drop(upload);
        assert_eq!(gone(), [heard[1].number, heard[0].number]);
    }

    #[test]
    #[ignore = "needs a Direct3D 12 GPU, run by hand and alone with --ignored"]
    fn a_device_made_before_is_heard_too() {
        // it loads Direct3D, as the game has by the time the mod starts
        software_gpu::device().unwrap();
        let earlier = first_card().unwrap();
        let listener = Listener {
            taken: |block| TAKEN.with_borrow_mut(|taken| taken.push(block)),
            gone: |number| GONE.with_borrow_mut(|gone| gone.push(number)),
        };
        assert_eq!(install(listener).unwrap(), 6);
        let upload = com::create_upload(earlier.as_ptr(), 3 << 20).unwrap();
        assert_eq!(taken().len(), 1);
        drop(upload);
        assert_eq!(gone().len(), 1);
    }

    #[test]
    fn a_block_s_kind_goes_by_where_its_memory_is() {
        for (kind, pool, known) in [
            (1, 0, None),
            (2, 0, Some(Kind::Upload)),
            (3, 0, Some(Kind::Readback)),
            (4, 1, Some(Kind::Custom)),
            // the card's own memory, taken by its pool
            (4, 2, None),
            // the card's own memory the processor may write
            (5, 0, None),
        ] {
            let heap = D3d12HeapProperties {
                kind,
                memory_pool_preference: pool,
                ..D3d12HeapProperties::default()
            };
            assert_eq!(kind_of(&raw const heap), known, "{kind} in pool {pool}");
        }
        assert_eq!(kind_of(ptr::null()), None);
    }

    #[test]
    fn a_heap_and_a_resource_say_how_big_they_are() {
        let upload = D3d12HeapProperties {
            kind: D3D12_HEAP_TYPE_UPLOAD,
            ..D3d12HeapProperties::default()
        };
        let heap = D3d12HeapDesc {
            bytes: 64 << 20,
            properties: upload,
            ..D3d12HeapDesc::default()
        };
        assert_eq!(
            about_heap(&raw const heap),
            Some((Kind::Upload, true, Some(64 << 20)))
        );
        let buffer = D3d12ResourceDesc {
            dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            width: 1_000,
            ..D3d12ResourceDesc::default()
        };
        let texture = D3d12ResourceDesc {
            dimension: 3,
            ..buffer
        };
        for (desc, bytes) in [(buffer, Some(1_000)), (texture, None)] {
            assert_eq!(
                about_resource(&raw const upload, &raw const desc),
                Some((Kind::Upload, false, bytes))
            );
        }
        assert_eq!(about_heap(ptr::null()), None);
        assert_eq!(about_resource(&raw const upload, ptr::null()), None);
    }
}
