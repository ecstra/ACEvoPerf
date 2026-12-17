//! The few Direct3D 12 entries the development build's GPU timer calls,
//! written by hand since `windows-sys` carries no D3D12. Slot positions and
//! layouts follow `d3d12.h`, and the assertions below hold them.

use core::ffi::c_void;
use core::mem::offset_of;

use windows_sys::core::{GUID, HRESULT};

use crate::dxgi::IUnknownVtbl;

pub const IID_ID3D12_DEVICE: GUID = GUID::from_u128(0x1898_19f1_1db6_4b57_be54_1821_339b_85f7);
pub const IID_ID3D12_COMMAND_QUEUE: GUID =
    GUID::from_u128(0x0ec8_70a6_5d7e_4c22_8cfc_5baa_e076_16ed);
pub const IID_ID3D12_COMMAND_ALLOCATOR: GUID =
    GUID::from_u128(0x6102_dee4_af59_4b09_b999_b44d_73f0_9b24);
pub const IID_ID3D12_GRAPHICS_COMMAND_LIST: GUID =
    GUID::from_u128(0x5b16_0d0f_ac1b_4185_8ba8_b3ae_42a5_a455);
pub const IID_ID3D12_QUERY_HEAP: GUID = GUID::from_u128(0x0d96_58ae_ed45_469e_a61d_970e_c583_cab4);
pub const IID_ID3D12_RESOURCE: GUID = GUID::from_u128(0x6964_42be_a72e_4059_bc79_5b5c_9804_0fad);
pub const IID_ID3D12_FENCE: GUID = GUID::from_u128(0x0a75_3dcf_c4d8_4b91_adf6_be5a_60d9_5a76);

/// The private data key `SetName` stores an object's wide name under.
pub const WKPDID_D3D_DEBUG_OBJECT_NAME_W: GUID =
    GUID::from_u128(0x4cca_5fd8_921f_42c8_8566_70ca_f2a9_b741);
/// The key some engines store a narrow name under through `SetPrivateData`.
pub const WKPDID_D3D_DEBUG_OBJECT_NAME: GUID =
    GUID::from_u128(0x429b_8c22_9188_4b0c_8742_acb0_bf85_c200);

pub const D3D_FEATURE_LEVEL_11_0: i32 = 0xb000;

pub const D3D12_COMMAND_LIST_TYPE_DIRECT: i32 = 0;
pub const D3D12_COMMAND_LIST_TYPE_COMPUTE: i32 = 2;
pub const D3D12_COMMAND_LIST_TYPE_COPY: i32 = 3;
pub const D3D12_QUERY_HEAP_TYPE_TIMESTAMP: i32 = 1;
pub const D3D12_QUERY_TYPE_TIMESTAMP: i32 = 2;
pub const D3D12_HEAP_TYPE_READBACK: i32 = 3;
pub const D3D12_RESOURCE_DIMENSION_BUFFER: i32 = 1;
pub const D3D12_TEXTURE_LAYOUT_ROW_MAJOR: i32 = 1;
pub const D3D12_RESOURCE_STATE_COPY_DEST: i32 = 0x400;

/// `D3D12CreateDevice`, resolved from `d3d12.dll` at run time.
pub type CreateDevice = unsafe extern "system" fn(
    adapter: *mut c_void,
    minimum_feature_level: i32,
    riid: *const GUID,
    device: *mut *mut c_void,
) -> HRESULT;

/// `ID3D12CommandQueue::ExecuteCommandLists`, the slot the timer hooks.
pub type ExecuteCommandLists =
    unsafe extern "system" fn(this: *mut c_void, count: u32, lists: *const *mut c_void);

/// `D3D12_COMMAND_QUEUE_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct D3d12CommandQueueDesc {
    pub kind: i32,
    pub priority: i32,
    pub flags: u32,
    pub node_mask: u32,
}

/// `D3D12_QUERY_HEAP_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12QueryHeapDesc {
    pub kind: i32,
    pub count: u32,
    pub node_mask: u32,
}

/// `D3D12_HEAP_PROPERTIES`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12HeapProperties {
    pub kind: i32,
    pub cpu_page_property: i32,
    pub memory_pool_preference: i32,
    pub creation_node_mask: u32,
    pub visible_node_mask: u32,
}

/// `DXGI_SAMPLE_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DxgiSampleDesc {
    pub count: u32,
    pub quality: u32,
}

/// `D3D12_RESOURCE_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12ResourceDesc {
    pub dimension: i32,
    pub alignment: u64,
    pub width: u64,
    pub height: u32,
    pub depth_or_array_size: u16,
    pub mip_levels: u16,
    pub format: u32,
    pub sample_desc: DxgiSampleDesc,
    pub layout: i32,
    pub flags: u32,
}

/// `D3D12_RANGE`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12Range {
    pub begin: usize,
    pub end: usize,
}

/// A vtable entry the mod never calls.
type Unused = usize;

/// `ID3D12Object`'s entries after `IUnknown`.
#[repr(C)]
pub struct ID3d12ObjectVtbl {
    pub unknown: IUnknownVtbl,
    pub get_private_data: unsafe extern "system" fn(
        this: *mut c_void,
        guid: *const GUID,
        size: *mut u32,
        data: *mut c_void,
    ) -> HRESULT,
    pub set_private_data: Unused,
    pub set_private_data_interface: Unused,
    pub set_name: unsafe extern "system" fn(this: *mut c_void, name: *const u16) -> HRESULT,
}

/// `ID3D12DeviceChild`, which every object a device makes starts with.
#[repr(C)]
pub struct ID3d12DeviceChildVtbl {
    pub object: ID3d12ObjectVtbl,
    pub get_device: unsafe extern "system" fn(
        this: *mut c_void,
        riid: *const GUID,
        device: *mut *mut c_void,
    ) -> HRESULT,
}

/// `ID3D12CommandQueue` up to `GetDesc`.
#[repr(C)]
pub struct ID3d12CommandQueueVtbl {
    pub child: ID3d12DeviceChildVtbl,
    pub tile_mappings: [Unused; 2],
    pub execute_command_lists: ExecuteCommandLists,
    pub events: [Unused; 3],
    pub signal:
        unsafe extern "system" fn(this: *mut c_void, fence: *mut c_void, value: u64) -> HRESULT,
    pub wait: Unused,
    pub get_timestamp_frequency:
        unsafe extern "system" fn(this: *mut c_void, frequency: *mut u64) -> HRESULT,
    pub get_clock_calibration:
        unsafe extern "system" fn(this: *mut c_void, gpu: *mut u64, cpu: *mut u64) -> HRESULT,
    /// Returns its struct through a hidden pointer after `this`, as MSVC's
    /// ABI for a C++ method that returns a struct has it.
    pub get_desc: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *mut D3d12CommandQueueDesc,
    ) -> *mut D3d12CommandQueueDesc,
}

/// `ID3D12Device` up to `CreateQueryHeap`.
#[repr(C)]
pub struct ID3d12DeviceVtbl {
    pub object: ID3d12ObjectVtbl,
    pub get_node_count: Unused,
    pub create_command_queue: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12CommandQueueDesc,
        riid: *const GUID,
        queue: *mut *mut c_void,
    ) -> HRESULT,
    pub create_command_allocator: unsafe extern "system" fn(
        this: *mut c_void,
        kind: i32,
        riid: *const GUID,
        allocator: *mut *mut c_void,
    ) -> HRESULT,
    pub pipeline_states: [Unused; 2],
    pub create_command_list: unsafe extern "system" fn(
        this: *mut c_void,
        node_mask: u32,
        kind: i32,
        allocator: *mut c_void,
        initial_state: *mut c_void,
        riid: *const GUID,
        list: *mut *mut c_void,
    ) -> HRESULT,
    pub views_and_heaps: [Unused; 14],
    pub create_committed_resource: unsafe extern "system" fn(
        this: *mut c_void,
        heap: *const D3d12HeapProperties,
        heap_flags: u32,
        desc: *const D3d12ResourceDesc,
        initial_state: i32,
        clear_value: *const c_void,
        riid: *const GUID,
        resource: *mut *mut c_void,
    ) -> HRESULT,
    pub heaps_and_sharing: [Unused; 8],
    pub create_fence: unsafe extern "system" fn(
        this: *mut c_void,
        initial_value: u64,
        flags: u32,
        riid: *const GUID,
        fence: *mut *mut c_void,
    ) -> HRESULT,
    pub removal_and_footprints: [Unused; 2],
    pub create_query_heap: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12QueryHeapDesc,
        riid: *const GUID,
        heap: *mut *mut c_void,
    ) -> HRESULT,
}

/// `ID3D12CommandAllocator`.
#[repr(C)]
pub struct ID3d12CommandAllocatorVtbl {
    pub child: ID3d12DeviceChildVtbl,
    pub reset: unsafe extern "system" fn(this: *mut c_void) -> HRESULT,
}

/// `ID3D12GraphicsCommandList` up to `ResolveQueryData`.
#[repr(C)]
pub struct ID3d12GraphicsCommandListVtbl {
    pub child: ID3d12DeviceChildVtbl,
    pub get_type: Unused,
    pub close: unsafe extern "system" fn(this: *mut c_void) -> HRESULT,
    pub reset: unsafe extern "system" fn(
        this: *mut c_void,
        allocator: *mut c_void,
        initial_state: *mut c_void,
    ) -> HRESULT,
    pub drawing_and_binding: [Unused; 42],
    pub end_query:
        unsafe extern "system" fn(this: *mut c_void, heap: *mut c_void, kind: i32, index: u32),
    pub resolve_query_data: unsafe extern "system" fn(
        this: *mut c_void,
        heap: *mut c_void,
        kind: i32,
        start: u32,
        count: u32,
        destination: *mut c_void,
        offset: u64,
    ),
}

/// `ID3D12Fence` up to `GetCompletedValue`.
#[repr(C)]
pub struct ID3d12FenceVtbl {
    pub child: ID3d12DeviceChildVtbl,
    pub get_completed_value: unsafe extern "system" fn(this: *mut c_void) -> u64,
}

/// `ID3D12Resource` up to `Unmap`.
#[repr(C)]
pub struct ID3d12ResourceVtbl {
    pub child: ID3d12DeviceChildVtbl,
    pub map: unsafe extern "system" fn(
        this: *mut c_void,
        subresource: u32,
        read_range: *const D3d12Range,
        data: *mut *mut c_void,
    ) -> HRESULT,
    pub unmap: Unused,
}

const SLOT: usize = size_of::<usize>();
const _: () = assert!(size_of::<D3d12CommandQueueDesc>() == 16);
const _: () = assert!(size_of::<D3d12QueryHeapDesc>() == 12);
const _: () = assert!(size_of::<D3d12HeapProperties>() == 20);
const _: () = assert!(size_of::<D3d12ResourceDesc>() == 56);
const _: () = assert!(offset_of!(D3d12ResourceDesc, width) == 16);
const _: () = assert!(offset_of!(D3d12ResourceDesc, format) == 32);
const _: () = assert!(offset_of!(D3d12ResourceDesc, layout) == 44);
const _: () = assert!(offset_of!(ID3d12ObjectVtbl, get_private_data) == 3 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceChildVtbl, get_device) == 7 * SLOT);
const _: () = assert!(offset_of!(ID3d12CommandQueueVtbl, execute_command_lists) == 10 * SLOT);
const _: () = assert!(offset_of!(ID3d12CommandQueueVtbl, signal) == 14 * SLOT);
const _: () = assert!(offset_of!(ID3d12CommandQueueVtbl, get_timestamp_frequency) == 16 * SLOT);
const _: () = assert!(offset_of!(ID3d12CommandQueueVtbl, get_clock_calibration) == 17 * SLOT);
const _: () = assert!(offset_of!(ID3d12CommandQueueVtbl, get_desc) == 18 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_command_queue) == 8 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_command_allocator) == 9 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_command_list) == 12 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_committed_resource) == 27 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_fence) == 36 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_query_heap) == 39 * SLOT);
const _: () = assert!(offset_of!(ID3d12CommandAllocatorVtbl, reset) == 8 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, close) == 9 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, reset) == 10 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, end_query) == 53 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, resolve_query_data) == 54 * SLOT);
const _: () = assert!(offset_of!(ID3d12FenceVtbl, get_completed_value) == 8 * SLOT);
const _: () = assert!(offset_of!(ID3d12ResourceVtbl, map) == 8 * SLOT);
