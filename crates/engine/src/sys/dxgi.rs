//! The few DXGI entries the memory sampler calls, written by hand since
//! `windows-sys` carries no DXGI. Slot positions and layouts follow
//! `dxgi.h` and `dxgi1_4.h`, and the assertions below hold them.

use core::ffi::c_void;
use core::mem::offset_of;

use windows_sys::core::{GUID, HRESULT};

pub const IID_IDXGI_FACTORY1: GUID = GUID::from_u128(0x770a_ae78_f26f_4dba_a829_253c_83d1_b387);
pub const IID_IDXGI_ADAPTER3: GUID = GUID::from_u128(0x6459_67a4_1392_4310_a798_8053_ce3e_93fd);
/// `IDXGIDevice`, which `CheckInterfaceSupport` answers with the driver's version.
pub const IID_IDXGI_DEVICE: GUID = GUID::from_u128(0x54ec_77fa_1377_44e6_8c32_88fd_5f44_c84c);

pub const DXGI_ERROR_NOT_FOUND: HRESULT = 0x887A_0002_u32.cast_signed();
pub const DXGI_ADAPTER_FLAG_SOFTWARE: u32 = 2;
pub const DXGI_MEMORY_SEGMENT_GROUP_LOCAL: u32 = 0;
pub const DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL: u32 = 1;

/// `CreateDXGIFactory1`, resolved from `dxgi.dll` at run time.
pub type CreateDxgiFactory1 =
    unsafe extern "system" fn(riid: *const GUID, factory: *mut *mut c_void) -> HRESULT;

/// `DXGI_ADAPTER_DESC1`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DxgiAdapterDesc1 {
    pub description: [u16; 128],
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub revision: u32,
    pub dedicated_video_memory: usize,
    pub dedicated_system_memory: usize,
    pub shared_system_memory: usize,
    pub adapter_luid_low: u32,
    pub adapter_luid_high: i32,
    pub flags: u32,
}

impl DxgiAdapterDesc1 {
    pub const ZEROED: Self = Self {
        description: [0; 128],
        vendor_id: 0,
        device_id: 0,
        sub_sys_id: 0,
        revision: 0,
        dedicated_video_memory: 0,
        dedicated_system_memory: 0,
        shared_system_memory: 0,
        adapter_luid_low: 0,
        adapter_luid_high: 0,
        flags: 0,
    };
}

/// `DXGI_QUERY_VIDEO_MEMORY_INFO`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DxgiQueryVideoMemoryInfo {
    pub budget: u64,
    pub current_usage: u64,
    pub available_for_reservation: u64,
    pub current_reservation: u64,
}

/// A vtable entry the mod never calls.
type Unused = usize;

/// `IUnknown`'s three entries, which open every COM vtable.
#[repr(C)]
pub struct IUnknownVtbl {
    pub query_interface: unsafe extern "system" fn(
        this: *mut c_void,
        riid: *const GUID,
        object: *mut *mut c_void,
    ) -> HRESULT,
    pub add_ref: unsafe extern "system" fn(this: *mut c_void) -> u32,
    pub release: unsafe extern "system" fn(this: *mut c_void) -> u32,
}

/// `IDXGIFactory1` up to `EnumAdapters1`.
#[repr(C)]
pub struct IDxgiFactory1Vtbl {
    pub unknown: IUnknownVtbl,
    pub object: [Unused; 4],
    pub factory: [Unused; 5],
    pub enum_adapters1: unsafe extern "system" fn(
        this: *mut c_void,
        adapter: u32,
        out: *mut *mut c_void,
    ) -> HRESULT,
}

/// `IDXGIAdapter3` up to `QueryVideoMemoryInfo`.
#[repr(C)]
pub struct IDxgiAdapter3Vtbl {
    pub unknown: IUnknownVtbl,
    pub object: [Unused; 4],
    pub enum_outputs: Unused,
    pub get_desc: Unused,
    pub check_interface_support: unsafe extern "system" fn(
        this: *mut c_void,
        interface: *const GUID,
        umd_version: *mut i64,
    ) -> HRESULT,
    pub get_desc1:
        unsafe extern "system" fn(this: *mut c_void, desc: *mut DxgiAdapterDesc1) -> HRESULT,
    pub get_desc2: Unused,
    pub content_protection: [Unused; 2],
    pub query_video_memory_info: unsafe extern "system" fn(
        this: *mut c_void,
        node_index: u32,
        segment_group: u32,
        info: *mut DxgiQueryVideoMemoryInfo,
    ) -> HRESULT,
}

/// `IDXGISwapChain3` up to `GetCurrentBackBufferIndex`.
#[repr(C)]
pub struct IDxgiSwapChain3Vtbl {
    pub unknown: IUnknownVtbl,
    pub object_and_device: [Unused; 5],
    pub present: unsafe extern "system" fn(this: *mut c_void, interval: u32, flags: u32) -> HRESULT,
    pub get_buffer: unsafe extern "system" fn(
        this: *mut c_void,
        number: u32,
        riid: *const GUID,
        buffer: *mut *mut c_void,
    ) -> HRESULT,
    pub sizes: [Unused; 8],
    pub get_desc1:
        unsafe extern "system" fn(this: *mut c_void, desc: *mut DxgiSwapChainDesc1) -> HRESULT,
    pub waits: [Unused; 17],
    pub get_current_back_buffer_index: unsafe extern "system" fn(this: *mut c_void) -> u32,
}

/// `DXGI_SWAP_CHAIN_DESC1`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DxgiSwapChainDesc1 {
    pub width: u32,
    pub height: u32,
    pub format: i32,
    pub stereo: i32,
    pub samples: [u32; 2],
    pub buffer_usage: u32,
    pub buffer_count: u32,
    pub scaling: i32,
    pub swap_effect: i32,
    pub alpha_mode: i32,
    pub flags: u32,
}

const SLOT: usize = size_of::<usize>();
/// The slot of `GetCurrentBackBufferIndex`, which the game's own code calls
/// by its number.
pub const CURRENT_PICTURE_SLOT: usize =
    offset_of!(IDxgiSwapChain3Vtbl, get_current_back_buffer_index) / SLOT;
const _: () = assert!(CURRENT_PICTURE_SLOT == 36);
const _: () = assert!(offset_of!(IDxgiSwapChain3Vtbl, present) == 8 * SLOT);
const _: () = assert!(offset_of!(IDxgiSwapChain3Vtbl, get_desc1) == 18 * SLOT);
const _: () = assert!(size_of::<DxgiSwapChainDesc1>() == 48);
const _: () = assert!(offset_of!(IDxgiSwapChain3Vtbl, get_buffer) == 9 * SLOT);
const _: () = assert!(size_of::<DxgiAdapterDesc1>() == 312);
const _: () = assert!(size_of::<DxgiQueryVideoMemoryInfo>() == 32);
const _: () = assert!(offset_of!(IDxgiFactory1Vtbl, enum_adapters1) == 12 * SLOT);
const _: () = assert!(offset_of!(IDxgiAdapter3Vtbl, check_interface_support) == 9 * SLOT);
const _: () = assert!(offset_of!(IDxgiAdapter3Vtbl, get_desc1) == 10 * SLOT);
const _: () = assert!(offset_of!(IDxgiAdapter3Vtbl, query_video_memory_info) == 14 * SLOT);
