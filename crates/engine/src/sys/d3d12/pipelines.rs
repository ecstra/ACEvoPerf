//! What keeps finished pipelines from one run to the next, Direct3D 12's
//! pipeline library, and the making of a pipeline from a row of parts.

use core::ffi::c_void;
use core::mem::offset_of;

use windows_sys::core::{GUID, HRESULT};

use super::{ID3d12DeviceChildVtbl, SLOT, Unused};

pub const IID_ID3D12_PIPELINE_LIBRARY1: GUID =
    GUID::from_u128(0x80ea_bf42_2568_4e5e_bd82_c37f_8696_1dc3);
pub const IID_ID3D12_DEVICE9: GUID = GUID::from_u128(0x4c80_e962_f032_4f60_bc9e_ebc2_cfa1_d83c);

/// The caches Direct3D and the driver keep on their own.
pub const D3D12_SHADER_CACHE_KIND_FLAG_IMPLICIT_D3D_CACHE_FOR_DRIVER: u32 = 0x1;
pub const D3D12_SHADER_CACHE_KIND_FLAG_IMPLICIT_D3D_CONVERSIONS: u32 = 0x2;
pub const D3D12_SHADER_CACHE_KIND_FLAG_IMPLICIT_DRIVER_MANAGED: u32 = 0x4;
pub const D3D12_SHADER_CACHE_CONTROL_FLAG_DISABLE: u32 = 0x1;

/// `D3D12_PIPELINE_STATE_STREAM_DESC`.
#[repr(C)]
pub struct D3d12PipelineStateStreamDesc {
    pub bytes: usize,
    pub parts: *const c_void,
}

/// `ID3D12Device2`, for the two calls the mod makes.
#[repr(C)]
pub struct ID3d12Device2Vtbl {
    before: [Unused; 44],
    pub create_pipeline_library: unsafe extern "system" fn(
        this: *mut c_void,
        blob: *const c_void,
        length: usize,
        riid: *const GUID,
        library: *mut *mut c_void,
    ) -> HRESULT,
    fences_and_residency: [Unused; 2],
    pub create_pipeline_state: unsafe extern "system" fn(
        this: *mut c_void,
        desc: *const D3d12PipelineStateStreamDesc,
        riid: *const GUID,
        pipeline: *mut *mut c_void,
    ) -> HRESULT,
}

/// `ID3D12Device9`, for the one call a development build makes.
#[repr(C)]
pub struct ID3d12Device9Vtbl {
    before: [Unused; 74],
    pub shader_cache_control:
        unsafe extern "system" fn(this: *mut c_void, kinds: u32, control: u32) -> HRESULT,
}

/// `ID3D12PipelineLibrary1`.
#[repr(C)]
pub struct ID3d12PipelineLibrary1Vtbl {
    pub child: ID3d12DeviceChildVtbl,
    pub store_pipeline: unsafe extern "system" fn(
        this: *mut c_void,
        name: *const u16,
        pipeline: *mut c_void,
    ) -> HRESULT,
    older_loads: [Unused; 2],
    pub get_serialized_size: unsafe extern "system" fn(this: *mut c_void) -> usize,
    pub serialize:
        unsafe extern "system" fn(this: *mut c_void, data: *mut c_void, size: usize) -> HRESULT,
    pub load_pipeline: unsafe extern "system" fn(
        this: *mut c_void,
        name: *const u16,
        desc: *const D3d12PipelineStateStreamDesc,
        riid: *const GUID,
        pipeline: *mut *mut c_void,
    ) -> HRESULT,
}

const _: () = assert!(offset_of!(ID3d12Device2Vtbl, create_pipeline_library) == 44 * SLOT);
// where the game itself calls it, 178h bytes into the table
const _: () = assert!(offset_of!(ID3d12Device2Vtbl, create_pipeline_state) == 0x178);
const _: () = assert!(offset_of!(ID3d12Device9Vtbl, shader_cache_control) == 74 * SLOT);
const _: () = assert!(offset_of!(ID3d12PipelineLibrary1Vtbl, store_pipeline) == 8 * SLOT);
const _: () = assert!(offset_of!(ID3d12PipelineLibrary1Vtbl, get_serialized_size) == 11 * SLOT);
const _: () = assert!(offset_of!(ID3d12PipelineLibrary1Vtbl, load_pipeline) == 13 * SLOT);
