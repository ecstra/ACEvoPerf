//! The Direct3D 12 calls the GPU timer and the tests' software graphics card
//! make, each through the object's own vtable, as safe functions over the
//! raw pointers the game and the runtime hand out. Every pointer passed in is
//! a live object of the interface its function names, which the caller holds
//! a reference to or the game passes in a call it is still inside.

#![expect(
    clippy::not_unsafe_ptr_arg_deref,
    reason = "the pointers come from the game's own calls or from an Owned, so the one promise above stands for every function here, and only code that may hold unsafe calls them"
)]

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use crate::sys::d3d12::drawing::{
    D3D12_SRV_DIMENSION_TEXTURE2D, D3D12_SRV_DIMENSION_TEXTURE2DMS, D3d12TextureViewDesc,
};
use crate::sys::d3d12::{
    D3D12_BARRIER_LAYOUT_COMMON, D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
    D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
    D3D12_FEATURE_D3D12_OPTIONS12, D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES,
    D3D12_HEAP_TYPE_DEFAULT, D3D12_HEAP_TYPE_READBACK, D3D12_HEAP_TYPE_UPLOAD,
    D3D12_QUERY_HEAP_TYPE_TIMESTAMP, D3D12_QUERY_TYPE_TIMESTAMP, D3D12_RESOURCE_DIMENSION_BUFFER,
    D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON,
    D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_GENERIC_READ,
    D3D12_TEXTURE_LAYOUT_ROW_MAJOR, D3d12CommandQueueDesc, D3d12CommandSignatureDesc,
    D3d12ComputePipelineStateDesc, D3d12DescriptorHeapDesc, D3d12HeapDesc, D3d12HeapProperties,
    D3d12IndirectArgumentDesc, D3d12Options12, D3d12QueryHeapDesc, D3d12Range, D3d12ResourceDesc,
    D3d12ShaderBytecode, DXGI_FORMAT_R32_FLOAT, DxgiSampleDesc, ID3d12CommandAllocatorVtbl,
    ID3d12CommandQueueVtbl, ID3d12DescriptorHeapVtbl, ID3d12Device10Vtbl, ID3d12DeviceChildVtbl,
    ID3d12DeviceVtbl, ID3d12FenceVtbl, ID3d12GraphicsCommandListVtbl, ID3d12ObjectVtbl,
    ID3d12ResourceVtbl, IID_ID3D12_COMMAND_ALLOCATOR, IID_ID3D12_COMMAND_QUEUE,
    IID_ID3D12_COMMAND_SIGNATURE, IID_ID3D12_DESCRIPTOR_HEAP, IID_ID3D12_DEVICE,
    IID_ID3D12_DEVICE10, IID_ID3D12_FENCE, IID_ID3D12_GRAPHICS_COMMAND_LIST, IID_ID3D12_HEAP,
    IID_ID3D12_PIPELINE_STATE, IID_ID3D12_QUERY_HEAP, IID_ID3D12_RESOURCE,
    IID_ID3D12_ROOT_SIGNATURE, Luid, WKPDID_D3D_DEBUG_OBJECT_NAME, WKPDID_D3D_DEBUG_OBJECT_NAME_W,
};
use crate::sys::dxgi::IUnknownVtbl;
use crate::sys::win32::GUID;

use crate::{orders, process};

/// The longest debug name read, in bytes.
const LONGEST_NAME: usize = 512;

/// The GPU's timestamp clock and the performance counter, read together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calibration {
    pub gpu: u64,
    pub counter: i64,
}

/// A reference of our own to a COM object, released when dropped.
pub struct Owned(NonNull<c_void>);

// SAFETY: Direct3D 12's device, queue, fence, heap, resource and list objects are free threaded, so a reference may move to and be released on any thread. Each allocator and list is only ever used by one thread at a time, under its queue timer's lock.
unsafe impl Send for Owned {}

impl Owned {
    pub fn as_ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }

    /// The object itself, which is never null.
    pub fn object(&self) -> NonNull<c_void> {
        self.0
    }

    /// Takes the reference a creating call wrote into `out`, where it wrote one.
    pub fn from_out(out: *mut c_void) -> Option<Owned> {
        NonNull::new(out).map(Owned)
    }

    /// Gives the reference up without releasing it, for a static or the game
    /// to keep.
    pub fn leak(self) -> *mut c_void {
        std::mem::ManuallyDrop::new(self).0.as_ptr()
    }

    /// Takes a new reference to a live object.
    pub fn add_ref(object: NonNull<c_void>) -> Owned {
        // SAFETY: the object is live, so its vtable starts with IUnknown's entries.
        let vtbl = unsafe { vtbl::<IUnknownVtbl>(object.as_ptr()) };
        // SAFETY: as above, taking the reference this Owned gives back when dropped.
        unsafe { (vtbl.add_ref)(object.as_ptr()) };
        Owned(object)
    }
}

impl Clone for Owned {
    fn clone(&self) -> Owned {
        Owned::add_ref(self.0)
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        let object = self.0.as_ptr();
        // SAFETY: the object is live, and this drop gives back the one reference this Owned holds.
        let vtbl = unsafe { vtbl::<IUnknownVtbl>(object) };
        // SAFETY: as above, releasing the reference this Owned took.
        unsafe { (vtbl.release)(object) };
    }
}

/// The object's vtable read as `T`.
///
/// # Safety
///
/// `object` is a live COM object whose vtable starts with the entries of `T`.
pub unsafe fn vtbl<T>(object: *mut c_void) -> &'static T {
    // SAFETY: a COM object's first field is the pointer to its vtable.
    let vtable = unsafe { object.cast::<*const T>().read() };
    // SAFETY: the vtable lives as long as the module that made the object, never unloaded while its objects live.
    unsafe { &*vtable }
}

/// Whether `object` looks like a COM object, by its structure alone: its
/// first field points into a loaded module, and so does that vtable's first
/// entry. Nothing is read that could fault.
pub fn plausible(object: *mut c_void) -> bool {
    let word = |address: usize| {
        let mut bytes = [0; size_of::<usize>()];
        process::read_memory(address, &mut bytes).then(|| usize::from_le_bytes(bytes))
    };
    word(object.addr())
        .filter(|&vtable| process::module_at(vtable).is_some())
        .and_then(word)
        .is_some_and(|first| process::module_at(first).is_some())
}

/// The address of `object`'s vtable, read without faulting.
pub fn vtable_address(object: *mut c_void) -> Option<usize> {
    let mut bytes = [0; size_of::<usize>()];
    process::read_memory(object.addr(), &mut bytes).then(|| usize::from_le_bytes(bytes))
}

/// A new reference to `object` through the interface `iid`.
pub fn query(object: *mut c_void, iid: &GUID) -> Option<Owned> {
    let mut out = ptr::null_mut();
    // SAFETY: the object is live, so its vtable starts with IUnknown's entries.
    let vtbl = unsafe { vtbl::<IUnknownVtbl>(object) };
    // SAFETY: the id and the out pointer outlive the call, which writes a new reference or nothing.
    let result = unsafe { (vtbl.query_interface)(object, iid, &raw mut out) };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// The object's debug name, the wide name `SetName` stores or else a narrow
/// one set through `SetPrivateData`.
pub fn name(object: *mut c_void) -> Option<String> {
    let mut wide = [0_u16; LONGEST_NAME / 2];
    if let Some(size) = private_data(
        object,
        &WKPDID_D3D_DEBUG_OBJECT_NAME_W,
        wide.as_mut_ptr().cast(),
        LONGEST_NAME,
    ) {
        return wide_name(wide.get(..size / 2).unwrap_or_default());
    }
    let mut narrow = [0_u8; LONGEST_NAME];
    private_data(
        object,
        &WKPDID_D3D_DEBUG_OBJECT_NAME,
        narrow.as_mut_ptr().cast(),
        LONGEST_NAME,
    )
    .and_then(|size| narrow_name(narrow.get(..size).unwrap_or_default()))
}

/// The name a wide debug name holds, up to its first NUL.
fn wide_name(units: &[u16]) -> Option<String> {
    let name = units.split(|&unit| unit == 0).next().unwrap_or_default();
    (!name.is_empty()).then(|| String::from_utf16_lossy(name))
}

/// The name a narrow debug name holds, up to its first NUL.
fn narrow_name(bytes: &[u8]) -> Option<String> {
    let name = bytes.split(|&byte| byte == 0).next().unwrap_or_default();
    (!name.is_empty()).then(|| String::from_utf8_lossy(name).into_owned())
}

/// Reads private data under `key` into the `room` bytes at `data`, and
/// answers how many it wrote.
fn private_data(object: *mut c_void, key: &GUID, data: *mut c_void, room: usize) -> Option<usize> {
    let mut size = u32::try_from(room).ok()?;
    // SAFETY: every Direct3D 12 object starts with ID3D12Object's entries.
    let vtbl = unsafe { vtbl::<ID3d12ObjectVtbl>(object) };
    // SAFETY: `data` holds `size` bytes and the call writes no more, or fails where the data is larger or absent.
    let result = unsafe { (vtbl.get_private_data)(object, key, &raw mut size, data) };
    if result < 0 {
        None
    } else {
        usize::try_from(size).ok()
    }
}

/// The device that made `child`.
pub fn device_of(child: *mut c_void) -> Option<Owned> {
    let mut out = ptr::null_mut();
    // SAFETY: the child is a live object a device made.
    let vtbl = unsafe { vtbl::<ID3d12DeviceChildVtbl>(child) };
    // SAFETY: the id and the out pointer outlive the call.
    let result = unsafe { (vtbl.get_device)(child, &IID_ID3D12_DEVICE, &raw mut out) };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// The queue's description.
pub fn queue_desc(queue: *mut c_void) -> D3d12CommandQueueDesc {
    let mut desc = D3d12CommandQueueDesc::default();
    // SAFETY: the queue is a live ID3D12CommandQueue.
    let vtbl = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
    // SAFETY: the struct outlives the call, which fills it through the hidden return pointer.
    unsafe { (vtbl.get_desc)(queue, &raw mut desc) };
    desc
}

/// The rate the queue's timestamps count at.
pub fn timestamp_frequency(queue: *mut c_void) -> Option<u64> {
    let mut frequency = 0;
    // SAFETY: the queue is a live ID3D12CommandQueue.
    let vtbl = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
    // SAFETY: the value outlives the call, which fills it.
    let result = unsafe { (vtbl.get_timestamp_frequency)(queue, &raw mut frequency) };
    (result >= 0 && frequency > 0).then_some(frequency)
}

/// The queue's GPU clock and the performance counter, read together.
pub fn clock_calibration(queue: *mut c_void) -> Option<Calibration> {
    let (mut gpu, mut cpu) = (0, 0);
    // SAFETY: the queue is a live ID3D12CommandQueue.
    let vtbl = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
    // SAFETY: both values outlive the call, which fills them.
    let result = unsafe { (vtbl.get_clock_calibration)(queue, &raw mut gpu, &raw mut cpu) };
    let counter = i64::try_from(cpu).ok()?;
    (result >= 0).then_some(Calibration { gpu, counter })
}

/// Hands closed lists to the queue, all in one call. Where what is asked of
/// the queue goes into a line, this does too.
pub fn execute(queue: *mut c_void, lists: &[NonNull<c_void>]) {
    if let Some(line) = orders::line().filter(|line| line.takes(queue))
        && let Some(queue) = NonNull::new(queue)
    {
        line.lists(queue, lists);
        return;
    }
    let lists: Vec<*mut c_void> = lists.iter().map(|list| list.as_ptr()).collect();
    let count = u32::try_from(lists.len()).unwrap_or_default();
    // SAFETY: the queue is a live ID3D12CommandQueue.
    let vtbl = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
    // SAFETY: as many closed lists of the queue's own device and kind as it says, in an array that outlives the call.
    unsafe { (vtbl.execute_command_lists)(queue, count, lists.as_ptr()) };
}

/// Has the queue set `fence` to `value` once the work handed to it before
/// is done. Where what is asked of the queue goes into a line, this does too.
pub fn signal(queue: *mut c_void, fence: *mut c_void, value: u64) -> bool {
    if let Some(line) = orders::line().filter(|line| line.takes(queue))
        && let (Some(queue), Some(fence)) = (NonNull::new(queue), NonNull::new(fence))
    {
        line.signal(queue, fence, value);
        return true;
    }
    // SAFETY: the queue is a live ID3D12CommandQueue.
    let vtbl = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
    // SAFETY: the fence is a live ID3D12Fence of the queue's own device.
    unsafe { (vtbl.signal)(queue, fence, value) >= 0 }
}

/// A new command queue of `kind` on `device`.
pub fn create_queue(device: *mut c_void, kind: i32) -> Option<Owned> {
    let desc = D3d12CommandQueueDesc {
        kind,
        ..D3d12CommandQueueDesc::default()
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the description, the id and the out pointer outlive the call.
    let result = unsafe {
        (vtbl.create_command_queue)(
            device,
            &raw const desc,
            &IID_ID3D12_COMMAND_QUEUE,
            &raw mut out,
        )
    };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// A new command allocator of `kind` on `device`.
pub fn create_allocator(device: *mut c_void, kind: i32) -> Option<Owned> {
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the id and the out pointer outlive the call.
    let result = unsafe {
        (vtbl.create_command_allocator)(device, kind, &IID_ID3D12_COMMAND_ALLOCATOR, &raw mut out)
    };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// A new graphics command list of `kind` on `device`, closed at once.
pub fn create_list(device: *mut c_void, kind: i32, allocator: *mut c_void) -> Option<Owned> {
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the allocator is a live allocator of the same kind, with no list recording into it, and the id and out pointer outlive the call.
    let result = unsafe {
        (vtbl.create_command_list)(
            device,
            0,
            kind,
            allocator,
            ptr::null_mut(),
            &IID_ID3D12_GRAPHICS_COMMAND_LIST,
            &raw mut out,
        )
    };
    let list = if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }?;
    close(list.as_ptr()).then_some(list)
}

/// A new heap of `count` timestamp queries on `device`.
pub fn create_timestamp_heap(device: *mut c_void, count: u32) -> Option<Owned> {
    let desc = D3d12QueryHeapDesc {
        kind: D3D12_QUERY_HEAP_TYPE_TIMESTAMP,
        count,
        node_mask: 0,
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the description, the id and the out pointer outlive the call.
    let result = unsafe {
        (vtbl.create_query_heap)(
            device,
            &raw const desc,
            &IID_ID3D12_QUERY_HEAP,
            &raw mut out,
        )
    };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// A new buffer of `bytes` the CPU reads back, in the copy destination
/// state the query resolves write in.
pub fn create_readback(device: *mut c_void, bytes: u64) -> Option<Owned> {
    create_buffer(
        device,
        bytes,
        D3D12_HEAP_TYPE_READBACK,
        D3D12_RESOURCE_STATE_COPY_DEST,
        0,
    )
}

/// A new buffer of `bytes` in the card's own memory, which its shaders may
/// write.
pub fn create_card_buffer(device: *mut c_void, bytes: u64) -> Option<Owned> {
    create_buffer(
        device,
        bytes,
        D3D12_HEAP_TYPE_DEFAULT,
        D3D12_RESOURCE_STATE_COMMON,
        D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
    )
}

/// A new buffer of `bytes` the CPU writes and the card copies from.
pub fn create_upload(device: *mut c_void, bytes: u64) -> Option<Owned> {
    create_buffer(
        device,
        bytes,
        D3D12_HEAP_TYPE_UPLOAD,
        D3D12_RESOURCE_STATE_GENERIC_READ,
        0,
    )
}

fn create_buffer(
    device: *mut c_void,
    bytes: u64,
    heap: i32,
    state: i32,
    flags: u32,
) -> Option<Owned> {
    let heap = D3d12HeapProperties {
        kind: heap,
        ..D3d12HeapProperties::default()
    };
    let desc = D3d12ResourceDesc {
        dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        width: bytes,
        height: 1,
        depth_or_array_size: 1,
        mip_levels: 1,
        sample_desc: DxgiSampleDesc {
            count: 1,
            quality: 0,
        },
        layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        flags,
        ..D3d12ResourceDesc::default()
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the heap properties, the description, the id and the out pointer outlive the call, and a buffer takes no clear value.
    let result = unsafe {
        (vtbl.create_committed_resource)(
            device,
            &raw const heap,
            0,
            &raw const desc,
            state,
            ptr::null(),
            &IID_ID3D12_RESOURCE,
            &raw mut out,
        )
    };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// New memory of `bytes` on the card for the blocks of textures.
pub fn create_texture_memory(device: *mut c_void, bytes: u64) -> Option<Owned> {
    let desc = D3d12HeapDesc {
        bytes,
        properties: D3d12HeapProperties {
            kind: D3D12_HEAP_TYPE_DEFAULT,
            ..D3d12HeapProperties::default()
        },
        alignment: 0,
        flags: D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES,
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the description, the id and the out pointer outlive the call.
    let result =
        unsafe { (vtbl.create_heap)(device, &raw const desc, &IID_ID3D12_HEAP, &raw mut out) };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// The id Windows gives the adapter `device` is on.
pub fn adapter_luid(device: *mut c_void) -> Luid {
    let mut luid = Luid::default();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the struct outlives the call, which fills it through the hidden return pointer.
    unsafe { (vtbl.get_adapter_luid)(device, &raw mut luid) };
    luid
}

/// Whether `device` lets a texture be read in another format than its own,
/// one of as many bits.
pub fn reads_in_other_formats(device: *mut c_void) -> bool {
    let mut options = D3d12Options12::default();
    let size = u32::try_from(size_of::<D3d12Options12>()).unwrap_or_default();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the struct is the one this feature is asked with, its size is right and it outlives the call.
    let result = unsafe {
        (vtbl.check_feature_support)(
            device,
            D3D12_FEATURE_D3D12_OPTIONS12,
            (&raw mut options).cast(),
            size,
        )
    };
    result >= 0 && options.relaxed_format_casting != 0
}

/// A texture as `desc` has it with no memory behind it yet, which may be read
/// in each of `formats`. None where Direct3D is too old for it or refuses.
pub fn create_texture_for_formats(
    device: *mut c_void,
    desc: &D3d12ResourceDesc,
    formats: &[u32],
) -> Option<Owned> {
    let newer = query(device, &IID_ID3D12_DEVICE10)?;
    let count = u32::try_from(formats.len()).ok()?;
    let mut out = ptr::null_mut();
    // SAFETY: the object answered to ID3D12Device10.
    let vtbl = unsafe { vtbl::<ID3d12Device10Vtbl>(newer.as_ptr()) };
    // SAFETY: the description, the formats with their count, the id and the out pointer outlive the call, and there is no clear value and no protected session.
    let result = unsafe {
        (vtbl.create_reserved_resource2)(
            newer.as_ptr(),
            desc,
            D3D12_BARRIER_LAYOUT_COMMON,
            ptr::null(),
            ptr::null_mut(),
            count,
            formats.as_ptr(),
            &IID_ID3D12_RESOURCE,
            &raw mut out,
        )
    };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// Tells Windows that nothing needs `heap` on the card any more, so its room
/// goes to whoever asks next. It has to be a live `ID3D12Heap` whose last
/// use on the card is over. Answers whether Windows took it.
pub fn evict(heap: *mut c_void) -> bool {
    let Some(device) = device_of(heap) else {
        return false;
    };
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device.as_ptr()) };
    // SAFETY: one live heap of that device in an array that outlives the call.
    unsafe { (vtbl.evict)(device.as_ptr(), 1, &raw const heap) >= 0 }
}

/// The description of a texture or buffer.
pub fn description(resource: *mut c_void) -> D3d12ResourceDesc {
    let mut desc = D3d12ResourceDesc::default();
    // SAFETY: the resource is a live ID3D12Resource.
    let vtbl = unsafe { vtbl::<ID3d12ResourceVtbl>(resource) };
    // SAFETY: the struct outlives the call, which fills it through the hidden return pointer.
    unsafe { (vtbl.get_desc)(resource, &raw mut desc) };
    desc
}

/// A new fence on `device`, at zero.
pub fn create_fence(device: *mut c_void) -> Option<Owned> {
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the id and the out pointer outlive the call.
    let result = unsafe { (vtbl.create_fence)(device, 0, 0, &IID_ID3D12_FENCE, &raw mut out) };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// Maps a buffer for the CPU for good, and answers where it lies.
pub fn map(resource: *mut c_void, bytes: usize) -> Option<NonNull<u64>> {
    let range = D3d12Range {
        begin: 0,
        end: bytes,
    };
    let mut data = ptr::null_mut();
    // SAFETY: the resource is a live ID3D12Resource.
    let vtbl = unsafe { vtbl::<ID3d12ResourceVtbl>(resource) };
    // SAFETY: the range and the out pointer outlive the call, and a buffer has the one subresource 0.
    let result = unsafe { (vtbl.map)(resource, 0, &raw const range, &raw mut data) };
    if result < 0 {
        None
    } else {
        NonNull::new(data.cast())
    }
}

/// Where a buffer lies on the card.
pub fn gpu_address(buffer: *mut c_void) -> u64 {
    // SAFETY: the buffer is a live ID3D12Resource.
    let vtbl = unsafe { vtbl::<ID3d12ResourceVtbl>(buffer) };
    // SAFETY: the call only reads the buffer's address.
    unsafe { (vtbl.get_gpu_virtual_address)(buffer) }
}

/// A heap of descriptors.
pub struct Heap {
    pub object: Owned,
    pub cpu_start: usize,
    /// Nought where no shader sees it.
    pub gpu_start: u64,
    /// The bytes from one place to the next.
    pub step: u32,
}

/// A heap with this many places for buffers and textures that shaders read.
pub fn create_shader_heap(device: *mut c_void, count: u32) -> Option<Heap> {
    let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
    let mut heap = create_heap(
        device,
        (kind, D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE),
        count,
    )?;
    let object = heap.object.as_ptr();
    // SAFETY: the heap is a live ID3D12DescriptorHeap.
    let table = unsafe { vtbl::<ID3d12DescriptorHeapVtbl>(object) };
    // SAFETY: the place outlives the call, which fills it through the hidden return pointer.
    unsafe { (table.get_gpu_start)(object, &raw mut heap.gpu_start) };
    Some(heap)
}

/// One of this kind and with these flags that no shader sees yet.
pub fn create_heap(device: *mut c_void, (kind, flags): (i32, i32), count: u32) -> Option<Heap> {
    let desc = D3d12DescriptorHeapDesc {
        kind,
        count,
        flags,
        node_mask: 0,
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the description, the id and the out pointer outlive the call.
    let result = unsafe {
        (table.create_descriptor_heap)(
            device,
            &raw const desc,
            &IID_ID3D12_DESCRIPTOR_HEAP,
            &raw mut out,
        )
    };
    if result < 0 {
        return None;
    }
    let object = Owned::from_out(out)?;
    // SAFETY: the heap is a live ID3D12DescriptorHeap.
    let heap = unsafe { vtbl::<ID3d12DescriptorHeapVtbl>(object.as_ptr()) };
    let mut cpu_start = 0;
    // SAFETY: the place outlives the call, which fills it through the hidden return pointer.
    unsafe { (heap.get_cpu_start)(object.as_ptr(), &raw mut cpu_start) };
    Some(Heap {
        object,
        cpu_start,
        gpu_start: 0,
        // SAFETY: the call only answers the step between two places of a heap.
        step: unsafe { (table.get_descriptor_size)(device, kind) },
    })
}

/// Has shaders read the finest level of a depth, one float for each sample,
/// through this place of a heap of theirs that no list on its way reads.
pub fn see_depth(device: *mut c_void, depth: *mut c_void, samples: u32, place: usize) {
    let desc = D3d12TextureViewDesc {
        format: DXGI_FORMAT_R32_FLOAT,
        dimension: if samples > 1 {
            D3D12_SRV_DIMENSION_TEXTURE2DMS
        } else {
            D3D12_SRV_DIMENSION_TEXTURE2D
        },
        mapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        levels: u32::from(samples <= 1),
        ..D3d12TextureViewDesc::default()
    };
    // SAFETY: the device is a live ID3D12Device.
    let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the texture is a live depth whose kind shaders may read, the description outlives the call, and the place is one of a live heap's.
    unsafe {
        (table.create_shader_resource_view)(device, depth, (&raw const desc).cast(), place);
    }
}

/// The root signature a compiled shader carries along.
pub fn create_root_signature(device: *mut c_void, shader: &[u8]) -> Option<Owned> {
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the shader's bytes, the id and the out pointer outlive the call.
    let result = unsafe {
        (vtbl.create_root_signature)(
            device,
            0,
            shader.as_ptr().cast(),
            shader.len(),
            &IID_ID3D12_ROOT_SIGNATURE,
            &raw mut out,
        )
    };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// The compiled compute `shader` made ready to run with this root signature.
pub fn create_compute_pipeline(
    device: *mut c_void,
    root_signature: *mut c_void,
    shader: &[u8],
) -> Option<Owned> {
    let desc = D3d12ComputePipelineStateDesc {
        root_signature,
        shader: D3d12ShaderBytecode {
            bytes: shader.as_ptr().cast(),
            length: shader.len(),
        },
        node_mask: 0,
        cached: D3d12ShaderBytecode {
            bytes: ptr::null(),
            length: 0,
        },
        flags: 0,
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the description, the shader it names, the live root signature, the id and the out pointer outlive the call.
    let result = unsafe {
        (vtbl.create_compute_pipeline_state)(
            device,
            &raw const desc,
            &IID_ID3D12_PIPELINE_STATE,
            &raw mut out,
        )
    };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// What the card is to read out of each `stride` bytes of a buffer of
/// commands that change parameters of this root signature.
pub fn create_command_signature(
    device: *mut c_void,
    root_signature: *mut c_void,
    stride: u32,
    arguments: &[D3d12IndirectArgumentDesc],
) -> Option<Owned> {
    let desc = D3d12CommandSignatureDesc {
        stride,
        argument_count: u32::try_from(arguments.len()).ok()?,
        arguments: arguments.as_ptr(),
        node_mask: 0,
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let vtbl = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the description, the arguments it names, the live root signature, the id and the out pointer outlive the call.
    let result = unsafe {
        (vtbl.create_command_signature)(
            device,
            &raw const desc,
            root_signature,
            &IID_ID3D12_COMMAND_SIGNATURE,
            &raw mut out,
        )
    };
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// Gives an object a name that tools show. It works without one too, so
/// nothing depends on whether Direct3D took it.
pub fn set_name(object: *mut c_void, name: &str) -> bool {
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    // SAFETY: every Direct3D 12 object starts with ID3D12Object's entries.
    let vtbl = unsafe { vtbl::<ID3d12ObjectVtbl>(object) };
    // SAFETY: the name ends in a NUL and outlives the call, which copies it.
    unsafe { (vtbl.set_name)(object, wide.as_ptr()) >= 0 }
}

/// The value the fence has reached.
pub fn completed(fence: *mut c_void) -> u64 {
    // SAFETY: the fence is a live ID3D12Fence.
    let vtbl = unsafe { vtbl::<ID3d12FenceVtbl>(fence) };
    // SAFETY: the call only reads the fence's value.
    unsafe { (vtbl.get_completed_value)(fence) }
}

/// Frees the memory an allocator's lists used, once the GPU is done with it.
pub fn reset_allocator(allocator: *mut c_void) -> bool {
    // SAFETY: the allocator is a live ID3D12CommandAllocator.
    let vtbl = unsafe { vtbl::<ID3d12CommandAllocatorVtbl>(allocator) };
    // SAFETY: the caller resets it only once the GPU has finished every list recorded into it.
    unsafe { (vtbl.reset)(allocator) >= 0 }
}

/// Records one timestamp into a closed list, and with `resolve` the copy of
/// the stamps into the readback buffer, then closes it again.
pub fn record_stamp(
    list: *mut c_void,
    allocator: *mut c_void,
    heap: *mut c_void,
    index: u32,
    resolve: Option<Resolve>,
) -> bool {
    if !reopen(list, allocator) {
        return false;
    }
    // SAFETY: the list is a live ID3D12GraphicsCommandList.
    let vtbl = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
    // SAFETY: the heap is a live timestamp heap and the index lies inside it.
    unsafe { (vtbl.end_query)(list, heap, D3D12_QUERY_TYPE_TIMESTAMP, index) };
    if let Some(resolve) = resolve {
        // SAFETY: the stamps lie inside the heap and their eight bytes each land inside the readback buffer, which stays in the copy destination state.
        unsafe {
            (vtbl.resolve_query_data)(
                list,
                heap,
                D3D12_QUERY_TYPE_TIMESTAMP,
                resolve.first,
                resolve.count,
                resolve.buffer,
                resolve.offset,
            );
        }
    }
    close(list)
}

/// Where a list copies its stamps to.
#[derive(Clone, Copy)]
pub struct Resolve {
    pub first: u32,
    pub count: u32,
    pub buffer: *mut c_void,
    pub offset: u64,
}

/// Has a closed list the GPU is done with record again, into `allocator`.
pub fn reopen(list: *mut c_void, allocator: *mut c_void) -> bool {
    // SAFETY: the list is a live ID3D12GraphicsCommandList.
    let vtbl = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
    // SAFETY: the list is closed and not executing, and the allocator is of its kind with no other list recording into it.
    unsafe { (vtbl.reset)(list, allocator, ptr::null_mut()) >= 0 }
}

/// Closes a recording list.
pub fn close(list: *mut c_void) -> bool {
    // SAFETY: the list is a live ID3D12GraphicsCommandList.
    let vtbl = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
    // SAFETY: the list is recording, opened by its creation or by reopen.
    unsafe { (vtbl.close)(list) >= 0 }
}

/// A new reference to `object` as an `ID3D12Device`, confirming it is one.
pub fn as_device(object: *mut c_void) -> Option<Owned> {
    query(object, &IID_ID3D12_DEVICE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_name_ends_at_its_nul() {
        let units: Vec<u16> = "csmWrite\0junk".encode_utf16().collect();
        assert_eq!(wide_name(&units).as_deref(), Some("csmWrite"));
        let unterminated: Vec<u16> = "ZPrepass static".encode_utf16().collect();
        assert_eq!(wide_name(&unterminated).as_deref(), Some("ZPrepass static"));
    }

    #[test]
    fn an_empty_name_is_no_name() {
        assert_eq!(wide_name(&[0, 65]), None);
        assert_eq!(wide_name(&[]), None);
        assert_eq!(narrow_name(b"\0x"), None);
        assert_eq!(narrow_name(b""), None);
    }

    #[test]
    fn a_narrow_name_ends_at_its_nul() {
        assert_eq!(
            narrow_name(b"volumetrics\0").as_deref(),
            Some("volumetrics")
        );
        assert_eq!(narrow_name(b"AO").as_deref(), Some("AO"));
    }
}
