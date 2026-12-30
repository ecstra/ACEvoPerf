//! The calls of a device that take memory, for a recorder that listens to
//! them. Each place in the device's table of calls follows `d3d12.h`.

use core::ffi::c_void;

use windows_sys::core::{GUID, HRESULT};

use super::{D3d12HeapDesc, D3d12HeapProperties, D3d12ResourceDesc};

/// `ID3D12Device4`, `ID3D12Device8` and `ID3D12Device10`, each with calls the
/// ones before it have not.
pub const IID_ID3D12_DEVICE4: GUID = GUID::from_u128(0xe865_df17_a9ee_46f9_a463_3098_315a_a2e5);
pub const IID_ID3D12_DEVICE8: GUID = GUID::from_u128(0x9218_e6bb_f944_4f7e_a75c_b1b2_c7b7_01f3);
pub const IID_ID3D12_DEVICE10: GUID = GUID::from_u128(0x517f_8718_aa66_49f9_b02b_a7ab_89c0_6031);

/// `D3D12_HEAP_TYPE_CUSTOM`, whose pool says where the memory is.
pub const D3D12_HEAP_TYPE_CUSTOM: i32 = 4;
/// `D3D12_MEMORY_POOL_L0`, the system's memory.
pub const D3D12_MEMORY_POOL_L0: i32 = 1;

pub const CREATE_COMMITTED_RESOURCE_SLOT: usize = 27;
pub const CREATE_HEAP_SLOT: usize = 28;
pub const CREATE_COMMITTED_RESOURCE1_SLOT: usize = 53;
pub const CREATE_HEAP1_SLOT: usize = 54;
pub const CREATE_COMMITTED_RESOURCE2_SLOT: usize = 69;
pub const CREATE_COMMITTED_RESOURCE3_SLOT: usize = 76;

/// `ID3D12Device::CreateCommittedResource`.
pub type CreateCommittedResource = unsafe extern "system" fn(
    this: *mut c_void,
    heap: *const D3d12HeapProperties,
    heap_flags: u32,
    desc: *const D3d12ResourceDesc,
    initial_state: i32,
    clear_value: *const c_void,
    riid: *const GUID,
    resource: *mut *mut c_void,
) -> HRESULT;

/// `ID3D12Device::CreateHeap`.
pub type CreateHeap = unsafe extern "system" fn(
    this: *mut c_void,
    desc: *const D3d12HeapDesc,
    riid: *const GUID,
    heap: *mut *mut c_void,
) -> HRESULT;

/// `ID3D12Device4::CreateCommittedResource1`, and
/// `ID3D12Device8::CreateCommittedResource2`, whose longer description starts
/// as this one does.
pub type CreateCommittedResource1 = unsafe extern "system" fn(
    this: *mut c_void,
    heap: *const D3d12HeapProperties,
    heap_flags: u32,
    desc: *const D3d12ResourceDesc,
    initial_state: i32,
    clear_value: *const c_void,
    session: *mut c_void,
    riid: *const GUID,
    resource: *mut *mut c_void,
) -> HRESULT;

/// `ID3D12Device4::CreateHeap1`.
pub type CreateHeap1 = unsafe extern "system" fn(
    this: *mut c_void,
    desc: *const D3d12HeapDesc,
    session: *mut c_void,
    riid: *const GUID,
    heap: *mut *mut c_void,
) -> HRESULT;

/// `ID3D12Device10::CreateCommittedResource3`, with the longer description.
pub type CreateCommittedResource3 = unsafe extern "system" fn(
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
) -> HRESULT;
