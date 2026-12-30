//! The few Direct3D 12 entries the mod, the development build's GPU timer and
//! the shader tests' software graphics card call, written by hand since
//! `windows-sys` carries no D3D12. Slot positions and layouts follow
//! `d3d12.h`, and the assertions below hold them.

use core::ffi::c_void;
use core::mem::offset_of;

use windows_sys::core::{GUID, HRESULT};

use super::dxgi::IUnknownVtbl;
use drawing::{D3d12DepthViewDesc, D3d12GraphicsPipelineStateDesc};

pub mod drawing;
pub mod memory;
pub mod pipelines;

pub const IID_ID3D12_DEVICE: GUID = GUID::from_u128(0x1898_19f1_1db6_4b57_be54_1821_339b_85f7);
pub const IID_ID3D12_DEVICE10: GUID = GUID::from_u128(0x517f_8718_aa66_49f9_b02b_a7ab_89c0_6031);
pub const IID_ID3D12_COMMAND_QUEUE: GUID =
    GUID::from_u128(0x0ec8_70a6_5d7e_4c22_8cfc_5baa_e076_16ed);
pub const IID_ID3D12_COMMAND_ALLOCATOR: GUID =
    GUID::from_u128(0x6102_dee4_af59_4b09_b999_b44d_73f0_9b24);
pub const IID_ID3D12_GRAPHICS_COMMAND_LIST: GUID =
    GUID::from_u128(0x5b16_0d0f_ac1b_4185_8ba8_b3ae_42a5_a455);
pub const IID_ID3D12_HEAP: GUID = GUID::from_u128(0x6b3b_2502_6e51_45b3_90ee_9884_265e_8df3);
pub const IID_ID3D12_QUERY_HEAP: GUID = GUID::from_u128(0x0d96_58ae_ed45_469e_a61d_970e_c583_cab4);
pub const IID_ID3D12_RESOURCE: GUID = GUID::from_u128(0x6964_42be_a72e_4059_bc79_5b5c_9804_0fad);
pub const IID_ID3D12_FENCE: GUID = GUID::from_u128(0x0a75_3dcf_c4d8_4b91_adf6_be5a_60d9_5a76);
pub const IID_ID3D12_ROOT_SIGNATURE: GUID =
    GUID::from_u128(0xc54a_6b66_72df_4ee8_8be5_a946_a142_9214);
pub const IID_ID3D12_PIPELINE_STATE: GUID =
    GUID::from_u128(0x765a_30f3_f624_4c6f_a828_ace9_4862_2445);
pub const IID_ID3D12_DESCRIPTOR_HEAP: GUID =
    GUID::from_u128(0x8efb_471d_616c_4f49_90f7_127b_b763_fa51);
pub const IID_ID3D12_COMMAND_SIGNATURE: GUID =
    GUID::from_u128(0xc36a_797c_ec80_4f0a_8985_a7b2_4750_82d1);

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
pub const D3D12_HEAP_TYPE_DEFAULT: i32 = 1;
pub const D3D12_HEAP_TYPE_UPLOAD: i32 = 2;
pub const D3D12_HEAP_TYPE_READBACK: i32 = 3;
/// A heap for textures no pass draws into, which every card has.
pub const D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES: i32 = 0x44;
pub const D3D12_TILE_RANGE_FLAG_NONE: i32 = 0;
pub const D3D12_TILE_MAPPING_FLAG_NONE: i32 = 0;
pub const D3D12_TILE_COPY_FLAG_LINEAR_BUFFER_TO_SWIZZLED_TILED_RESOURCE: i32 = 2;
/// The layout of a texture whose memory is mapped tile by tile.
pub const D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE: i32 = 2;
pub const D3D12_RESOURCE_STATE_GENERIC_READ: i32 = 0xAC3;
pub const DXGI_FORMAT_R32_UINT: u32 = 42;
pub const DXGI_FORMAT_R16G16_UINT: u32 = 36;
pub const DXGI_FORMAT_R32G32_UINT: u32 = 17;
pub const DXGI_FORMAT_R16G16B16A16_FLOAT: u32 = 10;
pub const DXGI_FORMAT_R16G16B16A16_UNORM: u32 = 11;
pub const DXGI_FORMAT_R11G11B10_FLOAT: u32 = 26;
pub const D3D12_FEATURE_D3D12_OPTIONS12: i32 = 41;
pub const D3D12_BARRIER_LAYOUT_COMMON: i32 = 0;
pub const D3D12_RESOURCE_DIMENSION_BUFFER: i32 = 1;
pub const D3D12_TEXTURE_LAYOUT_ROW_MAJOR: i32 = 1;
pub const D3D12_RESOURCE_STATE_COPY_DEST: i32 = 0x400;
pub const D3D12_RESOURCE_STATE_COPY_SOURCE: i32 = 0x800;
/// The state Windows takes a finished picture in, the same as `COMMON`.
pub const D3D12_RESOURCE_STATE_PRESENT: i32 = 0;
pub const D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX: i32 = 0;
pub const D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT: i32 = 1;
/// The bytes a row of a texture fills up to where it lies in a buffer.
pub const D3D12_TEXTURE_DATA_PITCH_ALIGNMENT: u32 = 256;
pub const DXGI_FORMAT_R10G10B10A2_UNORM: u32 = 24;
pub const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;
pub const DXGI_FORMAT_R8G8B8A8_UNORM_SRGB: u32 = 29;
pub const DXGI_FORMAT_B8G8R8A8_UNORM: u32 = 87;
pub const DXGI_FORMAT_B8G8R8A8_UNORM_SRGB: u32 = 91;

pub const D3D12_HEAP_TYPE_CUSTOM: i32 = 4;
pub const D3D12_CPU_PAGE_PROPERTY_WRITE_BACK: i32 = 3;
pub const D3D12_MEMORY_POOL_L0: i32 = 1;
pub const D3D12_RESOURCE_DIMENSION_TEXTURE2D: i32 = 3;
pub const D3D12_TEXTURE_LAYOUT_UNKNOWN: i32 = 0;
pub const D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS: u32 = 4;
pub const D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS: u32 = 0x20;
pub const D3D12_DESCRIPTOR_RANGE_TYPE_UAV: i32 = 1;
pub const DXGI_FORMAT_R32G32_FLOAT: u32 = 16;
pub const D3D12_RESOURCE_STATE_COMMON: i32 = 0;
pub const DXGI_FORMAT_R32_FLOAT: u32 = 41;
pub const D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV: i32 = 0;
pub const D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE: i32 = 1;
pub const D3D12_DESCRIPTOR_RANGE_TYPE_SRV: i32 = 0;
pub const D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE: i32 = 0;
pub const D3D12_ROOT_PARAMETER_TYPE_CBV: i32 = 2;
pub const D3D12_ROOT_PARAMETER_TYPE_SRV: i32 = 3;
pub const D3D12_ROOT_PARAMETER_TYPE_UAV: i32 = 4;
pub const D3D_ROOT_SIGNATURE_VERSION_1: i32 = 1;

pub const D3D12_RESOURCE_BARRIER_TYPE_UAV: i32 = 2;
pub const D3D12_RESOURCE_STATE_INDEX_BUFFER: i32 = 0x2;
pub const D3D12_RESOURCE_STATE_UNORDERED_ACCESS: i32 = 0x8;
pub const D3D12_RESOURCE_STATE_DEPTH_WRITE: i32 = 0x10;
pub const D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE: i32 = 0x40;
pub const D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE: i32 = 0x80;
pub const D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL: u32 = 2;
pub const DXGI_FORMAT_D32_FLOAT: u32 = 40;
pub const D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT: i32 = 0x200;
pub const D3D12_INDIRECT_ARGUMENT_TYPE_DRAW_INDEXED: i32 = 1;
pub const D3D12_INDIRECT_ARGUMENT_TYPE_DISPATCH: i32 = 2;
pub const D3D12_INDIRECT_ARGUMENT_TYPE_CONSTANT: i32 = 5;
pub const D3D12_INDIRECT_ARGUMENT_TYPE_CONSTANT_BUFFER_VIEW: i32 = 6;
pub const D3D12_INDIRECT_ARGUMENT_TYPE_SHADER_RESOURCE_VIEW: i32 = 7;
pub const DXGI_FORMAT_R16_UINT: u32 = 57;
pub const DXGI_FORMAT_R32_TYPELESS: u32 = 39;
pub const D3D12_SRV_DIMENSION_BUFFER: i32 = 1;
/// The channels of a texel in their own order.
pub const D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING: u32 = 0x1688;
pub const D3D12_BUFFER_SRV_FLAG_RAW: u32 = 1;

/// `D3D12_INDEX_BUFFER_VIEW`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct D3d12IndexBufferView {
    pub at: u64,
    pub bytes: u32,
    pub format: u32,
}

/// `D3D12_INDIRECT_ARGUMENT_DESC`. A view names its parameter alone, a
/// constant its place there and how many there are too.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12IndirectArgumentDesc {
    pub kind: i32,
    pub parameter: u32,
    pub place: u32,
    pub count: u32,
}

/// `D3D12_COMMAND_SIGNATURE_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12CommandSignatureDesc {
    pub stride: u32,
    pub argument_count: u32,
    pub arguments: *const D3d12IndirectArgumentDesc,
    pub node_mask: u32,
}

/// `D3D12_SHADER_RESOURCE_VIEW_DESC` of a buffer.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12BufferViewDesc {
    pub format: u32,
    pub dimension: i32,
    pub mapping: u32,
    pub first: u64,
    pub count: u32,
    pub stride: u32,
    pub flags: u32,
}

/// `D3D12_CONSTANT_BUFFER_VIEW_DESC`, whose place and size are multiples of
/// 256 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12ConstantBufferViewDesc {
    pub at: u64,
    pub bytes: u32,
}

/// `D3D12SerializeRootSignature`, resolved from `d3d12.dll` at run time.
pub type SerializeRootSignature = unsafe extern "system" fn(
    desc: *const D3d12RootSignatureDesc,
    version: i32,
    blob: *mut *mut c_void,
    errors: *mut *mut c_void,
) -> HRESULT;

/// `D3D12_DESCRIPTOR_RANGE`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12DescriptorRange {
    pub kind: i32,
    pub count: u32,
    pub base_register: u32,
    pub register_space: u32,
    pub offset_in_table: u32,
}

/// `D3D12_ROOT_DESCRIPTOR_TABLE`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12RootDescriptorTable {
    pub count: u32,
    pub ranges: *const D3d12DescriptorRange,
}

/// `D3D12_ROOT_DESCRIPTOR`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12RootDescriptor {
    pub register: u32,
    pub register_space: u32,
}

/// The union inside `D3D12_ROOT_PARAMETER`, without its root constants.
#[repr(C)]
#[derive(Clone, Copy)]
pub union D3d12RootParameterBinding {
    pub table: D3d12RootDescriptorTable,
    pub descriptor: D3d12RootDescriptor,
}

/// `D3D12_ROOT_PARAMETER`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12RootParameter {
    pub kind: i32,
    pub binding: D3d12RootParameterBinding,
    pub visibility: i32,
}

/// `D3D12_ROOT_SIGNATURE_DESC`.
#[repr(C)]
pub struct D3d12RootSignatureDesc {
    pub parameter_count: u32,
    pub parameters: *const D3d12RootParameter,
    pub static_sampler_count: u32,
    pub static_samplers: *const c_void,
    pub flags: u32,
}

/// `D3D12_SHADER_BYTECODE`, which `D3D12_CACHED_PIPELINE_STATE` matches.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12ShaderBytecode {
    pub bytes: *const c_void,
    pub length: usize,
}

/// `D3D12_COMPUTE_PIPELINE_STATE_DESC`.
#[repr(C)]
pub struct D3d12ComputePipelineStateDesc {
    pub root_signature: *mut c_void,
    pub shader: D3d12ShaderBytecode,
    pub node_mask: u32,
    pub cached: D3d12ShaderBytecode,
    pub flags: u32,
}

/// `D3D12_DESCRIPTOR_HEAP_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12DescriptorHeapDesc {
    pub kind: i32,
    pub count: u32,
    pub flags: i32,
    pub node_mask: u32,
}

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

/// `D3D12_HEAP_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12HeapDesc {
    pub bytes: u64,
    pub properties: D3d12HeapProperties,
    pub alignment: u64,
    pub flags: i32,
}

/// `D3D12_TILED_RESOURCE_COORDINATE`, a tile of 64 KB by its place in one
/// level of a texture.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct D3d12TiledResourceCoordinate {
    pub x: u32,
    pub y: u32,
    pub z: u32,
    pub subresource: u32,
}

/// `D3D12_TILE_REGION_SIZE`, so many tiles row by row where no box is used.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12TileRegionSize {
    pub tiles: u32,
    pub use_box: i32,
    pub width: u32,
    pub height: u16,
    pub depth: u16,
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

/// `D3D12_RESOURCE_BARRIER` with the transition it holds, its kind and flags
/// 0 for a plain one. One that waits for writes has its own kind and names
/// the resource alone, or none for all of them.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12TransitionBarrier {
    pub kind: i32,
    pub flags: i32,
    pub resource: *mut c_void,
    pub subresource: u32,
    pub before: i32,
    pub after: i32,
}

/// `D3D12_PLACED_SUBRESOURCE_FOOTPRINT`, a texture's rows in a buffer.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12PlacedFootprint {
    pub offset: u64,
    pub format: u32,
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub row_pitch: u32,
}

/// The union inside `D3D12_TEXTURE_COPY_LOCATION`.
#[repr(C)]
#[derive(Clone, Copy)]
pub union D3d12CopyPlace {
    pub footprint: D3d12PlacedFootprint,
    pub subresource: u32,
}

/// `D3D12_TEXTURE_COPY_LOCATION`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12TextureCopyLocation {
    pub resource: *mut c_void,
    pub kind: i32,
    pub place: D3d12CopyPlace,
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
    pub set_private_data_interface: unsafe extern "system" fn(
        this: *mut c_void,
        guid: *const GUID,
        data: *mut c_void,
    ) -> HRESULT,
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
    pub update_tile_mappings: unsafe extern "system" fn(
        this: *mut c_void,
        resource: *mut c_void,
        regions: u32,
        starts: *const D3d12TiledResourceCoordinate,
        sizes: *const D3d12TileRegionSize,
        heap: *mut c_void,
        ranges: u32,
        range_flags: *const i32,
        range_starts: *const u32,
        range_tiles: *const u32,
        flags: i32,
    ),
    pub copy_tile_mappings: Unused,
    pub execute_command_lists: ExecuteCommandLists,
    pub events: [Unused; 3],
    pub signal:
        unsafe extern "system" fn(this: *mut c_void, fence: *mut c_void, value: u64) -> HRESULT,
    pub wait:
        unsafe extern "system" fn(this: *mut c_void, fence: *mut c_void, value: u64) -> HRESULT,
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

/// `ID3D12Device` up to `CreateCommandSignature`.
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
    pub create_graphics_pipeline_state: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12GraphicsPipelineStateDesc,
        riid: *const GUID,
        state: *mut *mut c_void,
    ) -> HRESULT,
    pub create_compute_pipeline_state: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12ComputePipelineStateDesc,
        riid: *const GUID,
        state: *mut *mut c_void,
    ) -> HRESULT,
    pub create_command_list: unsafe extern "system" fn(
        this: *mut c_void,
        node_mask: u32,
        kind: i32,
        allocator: *mut c_void,
        initial_state: *mut c_void,
        riid: *const GUID,
        list: *mut *mut c_void,
    ) -> HRESULT,
    pub check_feature_support: unsafe extern "system" fn(
        this: *mut c_void,
        feature: i32,
        data: *mut c_void,
        size: u32,
    ) -> HRESULT,
    pub create_descriptor_heap: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12DescriptorHeapDesc,
        riid: *const GUID,
        heap: *mut *mut c_void,
    ) -> HRESULT,
    pub get_descriptor_size: unsafe extern "system" fn(this: *mut c_void, kind: i32) -> u32,
    pub create_root_signature: unsafe extern "system" fn(
        this: *mut c_void,
        node_mask: u32,
        blob: *const c_void,
        length: usize,
        riid: *const GUID,
        signature: *mut *mut c_void,
    ) -> HRESULT,
    pub create_constant_buffer_view: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12ConstantBufferViewDesc,
        place: usize,
    ),
    pub create_shader_resource_view: unsafe extern "system" fn(
        this: *mut c_void,
        resource: *mut c_void,
        desc: *const c_void,
        place: usize,
    ),
    pub create_unordered_access_view: unsafe extern "system" fn(
        this: *mut c_void,
        resource: *mut c_void,
        counter: *mut c_void,
        desc: *const c_void,
        place: usize,
    ),
    pub create_render_target_view: Unused,
    pub create_depth_stencil_view: unsafe extern "system" fn(
        this: *mut c_void,
        resource: *mut c_void,
        desc: *const D3d12DepthViewDesc,
        place: usize,
    ),
    pub samplers_and_sizes: [Unused; 5],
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
    pub create_heap: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12HeapDesc,
        riid: *const GUID,
        heap: *mut *mut c_void,
    ) -> HRESULT,
    pub create_placed_resource: Unused,
    pub create_reserved_resource: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12ResourceDesc,
        initial_state: i32,
        clear_value: *const c_void,
        riid: *const GUID,
        resource: *mut *mut c_void,
    ) -> HRESULT,
    pub sharing_and_making_resident: [Unused; 4],
    pub evict: unsafe extern "system" fn(
        this: *mut c_void,
        count: u32,
        objects: *const *mut c_void,
    ) -> HRESULT,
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
    pub set_stable_power_state: Unused,
    pub create_command_signature: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12CommandSignatureDesc,
        root_signature: *mut c_void,
        riid: *const GUID,
        signature: *mut *mut c_void,
    ) -> HRESULT,
    pub get_resource_tiling: Unused,
    /// The adapter's id goes where `luid` points, which is answered too.
    pub get_adapter_luid:
        unsafe extern "system" fn(this: *mut c_void, luid: *mut Luid) -> *mut Luid,
}

/// `LUID`, by which Windows tells one adapter from another.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Luid {
    pub low: u32,
    pub high: i32,
}

/// `ID3D12Device10`, with what lies between it and `ID3D12Device`.
#[repr(C)]
pub struct ID3d12Device10Vtbl {
    pub device: ID3d12DeviceVtbl,
    pub between: [Unused; 34],
    pub create_reserved_resource2: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12ResourceDesc,
        initial_layout: i32,
        clear_value: *const c_void,
        protected_session: *mut c_void,
        castable_count: u32,
        castable_formats: *const u32,
        riid: *const GUID,
        resource: *mut *mut c_void,
    ) -> HRESULT,
}

/// `D3D12_FEATURE_DATA_D3D12_OPTIONS12`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct D3d12Options12 {
    pub statistics_include_culled: i32,
    pub enhanced_barriers: i32,
    /// Whether a texture may be read in another format of as many bits.
    pub relaxed_format_casting: i32,
}

/// `ID3D12CommandAllocator`.
#[repr(C)]
pub struct ID3d12CommandAllocatorVtbl {
    pub child: ID3d12DeviceChildVtbl,
    pub reset: unsafe extern "system" fn(this: *mut c_void) -> HRESULT,
}

/// `ID3D12GraphicsCommandList` up to `ExecuteIndirect`.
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
    pub clear_state: Unused,
    pub draw_instanced: unsafe extern "system" fn(
        this: *mut c_void,
        corners: u32,
        things: u32,
        first_corner: u32,
        first_thing: u32,
    ),
    pub draw_indexed_instanced: Unused,
    pub dispatch: unsafe extern "system" fn(this: *mut c_void, x: u32, y: u32, z: u32),
    pub copy_buffer_region: unsafe extern "system" fn(
        this: *mut c_void,
        to: *mut c_void,
        to_offset: u64,
        from: *mut c_void,
        from_offset: u64,
        bytes: u64,
    ),
    pub copy_texture_region: unsafe extern "system" fn(
        this: *mut c_void,
        to: *const D3d12TextureCopyLocation,
        x: u32,
        y: u32,
        z: u32,
        from: *const D3d12TextureCopyLocation,
        area: NoBox,
    ),
    pub copy_resource: Unused,
    pub copy_tiles: unsafe extern "system" fn(
        this: *mut c_void,
        resource: *mut c_void,
        start: *const D3d12TiledResourceCoordinate,
        size: *const D3d12TileRegionSize,
        buffer: *mut c_void,
        buffer_offset: u64,
        flags: i32,
    ),
    pub resolve_subresource: Unused,
    pub ia_set_primitive_topology: unsafe extern "system" fn(this: *mut c_void, topology: i32),
    pub rs_set_viewports:
        unsafe extern "system" fn(this: *mut c_void, count: u32, viewports: *const [f32; 6]),
    pub rs_set_scissor_rects:
        unsafe extern "system" fn(this: *mut c_void, count: u32, areas: *const [i32; 4]),
    pub fixed_state: [Unused; 2],
    pub set_pipeline_state: unsafe extern "system" fn(this: *mut c_void, state: *mut c_void),
    pub resource_barrier: unsafe extern "system" fn(
        this: *mut c_void,
        count: u32,
        barriers: *const D3d12TransitionBarrier,
    ),
    pub execute_bundle: Unused,
    pub set_descriptor_heaps:
        unsafe extern "system" fn(this: *mut c_void, count: u32, heaps: *const *mut c_void),
    pub set_compute_root_signature:
        unsafe extern "system" fn(this: *mut c_void, signature: *mut c_void),
    pub set_graphics_root_signature:
        unsafe extern "system" fn(this: *mut c_void, signature: *mut c_void),
    pub set_compute_root_descriptor_table:
        unsafe extern "system" fn(this: *mut c_void, parameter: u32, table: u64),
    pub set_graphics_root_descriptor_table: Unused,
    pub set_compute_root_32bit_constant: Unused,
    pub set_graphics_root_32bit_constant:
        unsafe extern "system" fn(this: *mut c_void, parameter: u32, value: u32, place: u32),
    pub set_compute_root_32bit_constants: unsafe extern "system" fn(
        this: *mut c_void,
        parameter: u32,
        count: u32,
        values: *const c_void,
        place: u32,
    ),
    pub set_graphics_root_32bit_constants: Unused,
    pub set_compute_root_constant_buffer_view:
        unsafe extern "system" fn(this: *mut c_void, parameter: u32, address: u64),
    pub set_graphics_root_constant_buffer_view: Unused,
    pub set_compute_root_shader_resource_view:
        unsafe extern "system" fn(this: *mut c_void, parameter: u32, address: u64),
    pub set_graphics_root_shader_resource_view:
        unsafe extern "system" fn(this: *mut c_void, parameter: u32, address: u64),
    pub set_compute_root_unordered_access_view:
        unsafe extern "system" fn(this: *mut c_void, parameter: u32, address: u64),
    pub set_graphics_root_unordered_access_view: Unused,
    pub ia_set_index_buffer:
        unsafe extern "system" fn(this: *mut c_void, view: *const D3d12IndexBufferView),
    pub vertices_and_output: [Unused; 2],
    pub om_set_render_targets: unsafe extern "system" fn(
        this: *mut c_void,
        count: u32,
        targets: *const usize,
        targets_lie_together: i32,
        depth: *const usize,
    ),
    pub clearing_and_queries: [Unused; 6],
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
    pub predication_and_events: [Unused; 4],
    pub execute_indirect: unsafe extern "system" fn(
        this: *mut c_void,
        signature: *mut c_void,
        most: u32,
        arguments: *mut c_void,
        arguments_offset: u64,
        count: *mut c_void,
        count_offset: u64,
    ),
}

/// `ID3D12Fence` up to `GetCompletedValue`.
#[repr(C)]
pub struct ID3d12FenceVtbl {
    pub child: ID3d12DeviceChildVtbl,
    pub get_completed_value: unsafe extern "system" fn(this: *mut c_void) -> u64,
}

/// `ID3D12DescriptorHeap`, whose getters return their struct through a
/// hidden pointer, as the queue's `GetDesc` does.
#[repr(C)]
pub struct ID3d12DescriptorHeapVtbl {
    pub child: ID3d12DeviceChildVtbl,
    pub get_desc: Unused,
    pub get_cpu_start:
        unsafe extern "system" fn(this: *mut c_void, start: *mut usize) -> *mut usize,
    pub get_gpu_start: unsafe extern "system" fn(this: *mut c_void, start: *mut u64) -> *mut u64,
}

/// `ID3DBlob`.
#[repr(C)]
pub struct ID3dBlobVtbl {
    pub unknown: IUnknownVtbl,
    pub get_buffer_pointer: unsafe extern "system" fn(this: *mut c_void) -> *const c_void,
    pub get_buffer_size: unsafe extern "system" fn(this: *mut c_void) -> usize,
}

pub const IID_ID3D12_DEBUG: GUID = GUID::from_u128(0x3444_88b7_6846_474b_b989_f027_4482_45e0);
pub const IID_ID3D12_INFO_QUEUE: GUID = GUID::from_u128(0x0742_a90b_c387_483f_b946_30a7_e4e6_1458);

/// The last of the kinds of message that say a call was wrong,
/// `D3D12_MESSAGE_SEVERITY_ERROR`.
pub const D3D12_MESSAGE_SEVERITY_ERROR: i32 = 1;

/// `D3D12GetDebugInterface`, resolved from `d3d12.dll` at run time.
pub type GetDebugInterface =
    unsafe extern "system" fn(riid: *const GUID, debug: *mut *mut c_void) -> HRESULT;

/// `ID3D12Debug`.
#[repr(C)]
pub struct ID3d12DebugVtbl {
    pub unknown: IUnknownVtbl,
    pub enable_debug_layer: unsafe extern "system" fn(this: *mut c_void),
}

/// `D3D12_MESSAGE`, whose text ends in a NUL.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12Message {
    pub category: i32,
    pub severity: i32,
    pub id: i32,
    pub text: *const core::ffi::c_char,
    pub length: usize,
}

/// `ID3D12InfoQueue` up to `GetNumStoredMessages`.
#[repr(C)]
pub struct ID3d12InfoQueueVtbl {
    pub unknown: IUnknownVtbl,
    pub set_limit: Unused,
    pub clear: Unused,
    pub get_message: unsafe extern "system" fn(
        this: *mut c_void,
        index: u64,
        message: *mut D3d12Message,
        length: *mut usize,
    ) -> HRESULT,
    pub allowed_and_denied: [Unused; 2],
    pub get_count: unsafe extern "system" fn(this: *mut c_void) -> u64,
}

/// `D3D12_BOX`, never filled, since a whole level is written or read at once.
pub type NoBox = *const c_void;

/// `ID3D12Resource` up to `ReadFromSubresource`.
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
    /// Returns its struct through a hidden pointer, as the queue's does.
    pub get_desc: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *mut D3d12ResourceDesc,
    ) -> *mut D3d12ResourceDesc,
    pub get_gpu_virtual_address: unsafe extern "system" fn(this: *mut c_void) -> u64,
    pub write_to_subresource: unsafe extern "system" fn(
        this: *mut c_void,
        subresource: u32,
        area: NoBox,
        data: *const c_void,
        row_bytes: u32,
        slice_bytes: u32,
    ) -> HRESULT,
    pub read_from_subresource: unsafe extern "system" fn(
        this: *mut c_void,
        data: *mut c_void,
        row_bytes: u32,
        slice_bytes: u32,
        subresource: u32,
        area: NoBox,
    ) -> HRESULT,
}

const SLOT: usize = size_of::<usize>();
const _: () = assert!(size_of::<D3d12CommandQueueDesc>() == 16);
const _: () = assert!(size_of::<D3d12QueryHeapDesc>() == 12);
const _: () = assert!(size_of::<D3d12HeapProperties>() == 20);
const _: () = assert!(size_of::<D3d12TransitionBarrier>() == 32);
const _: () = assert!(size_of::<D3d12PlacedFootprint>() == 32);
const _: () = assert!(size_of::<D3d12TextureCopyLocation>() == 48);
const _: () = assert!(offset_of!(D3d12TextureCopyLocation, place) == 16);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, copy_texture_region) == 16 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, copy_tiles) == 18 * SLOT);
const _: () = assert!(offset_of!(ID3d12CommandQueueVtbl, update_tile_mappings) == 8 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_heap) == 28 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_reserved_resource) == 30 * SLOT);
const _: () = assert!(size_of::<D3d12HeapDesc>() == 48);
const _: () = assert!(offset_of!(D3d12HeapDesc, alignment) == 32);
const _: () = assert!(size_of::<D3d12TiledResourceCoordinate>() == 16);
const _: () = assert!(size_of::<D3d12TileRegionSize>() == 16);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, resource_barrier) == 26 * SLOT);
const _: () = assert!(offset_of!(ID3d12ResourceVtbl, get_desc) == 10 * SLOT);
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
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_command_signature) == 41 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, check_feature_support) == 13 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, get_adapter_luid) == 43 * SLOT);
const _: () = assert!(offset_of!(ID3d12Device10Vtbl, create_reserved_resource2) == 78 * SLOT);
const _: () = assert!(size_of::<D3d12Options12>() == 12);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, copy_buffer_region) == 15 * SLOT);
const _: () = assert!(
    offset_of!(
        ID3d12GraphicsCommandListVtbl,
        set_compute_root_32bit_constants
    ) == 35 * SLOT
);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, ia_set_index_buffer) == 43 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, execute_indirect) == 59 * SLOT);
const _: () = assert!(offset_of!(ID3d12InfoQueueVtbl, get_message) == 5 * SLOT);
const _: () = assert!(offset_of!(ID3d12InfoQueueVtbl, get_count) == 8 * SLOT);
const _: () = assert!(size_of::<D3d12Message>() == 32);
const _: () = assert!(size_of::<D3d12IndexBufferView>() == 16);
const _: () = assert!(size_of::<D3d12IndirectArgumentDesc>() == 16);
const _: () = assert!(size_of::<D3d12CommandSignatureDesc>() == 24);
const _: () = assert!(size_of::<D3d12BufferViewDesc>() == 40);
const _: () = assert!(offset_of!(D3d12BufferViewDesc, first) == 16);
const _: () = assert!(offset_of!(ID3d12FenceVtbl, get_completed_value) == 8 * SLOT);
const _: () = assert!(offset_of!(ID3d12ResourceVtbl, map) == 8 * SLOT);
const _: () = assert!(size_of::<D3d12DescriptorRange>() == 20);
const _: () = assert!(size_of::<D3d12RootParameter>() == 32);
const _: () = assert!(offset_of!(D3d12RootParameter, visibility) == 24);
const _: () = assert!(size_of::<D3d12RootSignatureDesc>() == 40);
const _: () = assert!(size_of::<D3d12ComputePipelineStateDesc>() == 56);
const _: () = assert!(size_of::<D3d12DescriptorHeapDesc>() == 16);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_compute_pipeline_state) == 11 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_descriptor_heap) == 14 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_root_signature) == 16 * SLOT);
const _: () = assert!(size_of::<D3d12ConstantBufferViewDesc>() == 16);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_constant_buffer_view) == 17 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_shader_resource_view) == 18 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_graphics_pipeline_state) == 10 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_depth_stencil_view) == 21 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, draw_instanced) == 12 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, dispatch) == 14 * SLOT);
const _: () =
    assert!(offset_of!(ID3d12GraphicsCommandListVtbl, ia_set_primitive_topology) == 20 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, rs_set_viewports) == 21 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, rs_set_scissor_rects) == 22 * SLOT);
const _: () =
    assert!(offset_of!(ID3d12GraphicsCommandListVtbl, set_graphics_root_signature) == 30 * SLOT);
const _: () = assert!(
    offset_of!(
        ID3d12GraphicsCommandListVtbl,
        set_graphics_root_32bit_constant
    ) == 34 * SLOT
);
const _: () = assert!(
    offset_of!(
        ID3d12GraphicsCommandListVtbl,
        set_graphics_root_shader_resource_view
    ) == 40 * SLOT
);
const _: () =
    assert!(offset_of!(ID3d12GraphicsCommandListVtbl, om_set_render_targets) == 46 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, set_pipeline_state) == 25 * SLOT);
const _: () = assert!(offset_of!(ID3d12GraphicsCommandListVtbl, set_descriptor_heaps) == 28 * SLOT);
const _: () =
    assert!(offset_of!(ID3d12GraphicsCommandListVtbl, set_compute_root_signature) == 29 * SLOT);
const _: () = assert!(
    offset_of!(
        ID3d12GraphicsCommandListVtbl,
        set_compute_root_descriptor_table
    ) == 31 * SLOT
);
const _: () = assert!(
    offset_of!(
        ID3d12GraphicsCommandListVtbl,
        set_compute_root_constant_buffer_view
    ) == 37 * SLOT
);
const _: () = assert!(
    offset_of!(
        ID3d12GraphicsCommandListVtbl,
        set_compute_root_shader_resource_view
    ) == 39 * SLOT
);
const _: () = assert!(
    offset_of!(
        ID3d12GraphicsCommandListVtbl,
        set_compute_root_unordered_access_view
    ) == 41 * SLOT
);
const _: () = assert!(offset_of!(ID3d12DescriptorHeapVtbl, get_cpu_start) == 9 * SLOT);
const _: () = assert!(offset_of!(ID3dBlobVtbl, get_buffer_pointer) == 3 * SLOT);
const _: () = assert!(offset_of!(ID3d12ResourceVtbl, get_gpu_virtual_address) == 11 * SLOT);
const _: () = assert!(offset_of!(ID3d12ResourceVtbl, write_to_subresource) == 12 * SLOT);
const _: () = assert!(offset_of!(ID3d12ResourceVtbl, read_from_subresource) == 13 * SLOT);
const _: () = assert!(offset_of!(ID3d12DeviceVtbl, create_unordered_access_view) == 19 * SLOT);
