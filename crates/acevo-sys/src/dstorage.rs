//! DirectStorage's configuration structs and the entry points of the game's
//! `dstoragecore.dll`, laid out as `dstorage.h` 1.2 and the game's 1.2.2407
//! core have them.

use core::ffi::{c_char, c_void};

use windows_sys::core::{BOOL, GUID, HRESULT};

use crate::dxgi::IUnknownVtbl;

/// `DSTORAGE_CONFIGURATION`, what `DStorageSetConfiguration` takes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DStorageConfiguration {
    pub num_submit_threads: u32,
    pub num_built_in_cpu_decompression_threads: i32,
    pub force_mapping_layer: BOOL,
    pub disable_bypass_io: BOOL,
    pub disable_telemetry: BOOL,
    pub disable_gpu_decompression_metacommand: BOOL,
    pub disable_gpu_decompression: BOOL,
}

/// `DSTORAGE_CONFIGURATION1`, what `DStorageSetConfiguration1` and the core's
/// `DStorageSetConfigurationCore` take.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DStorageConfiguration1 {
    pub num_submit_threads: u32,
    pub num_built_in_cpu_decompression_threads: i32,
    pub force_mapping_layer: BOOL,
    pub disable_bypass_io: BOOL,
    pub disable_telemetry: BOOL,
    pub disable_gpu_decompression_metacommand: BOOL,
    pub disable_gpu_decompression: BOOL,
    pub force_file_buffering: BOOL,
}

const _: () = assert!(size_of::<DStorageConfiguration>() == 28);
const _: () = assert!(size_of::<DStorageConfiguration1>() == 32);

/// `DSTORAGE_COMPRESSION_FORMAT`, an enum with `UINT8` underneath.
pub type DStorageCompressionFormat = u8;

/// `DStorageGetFactoryCore`, which takes what `DStorageGetFactory` takes.
pub type GetFactoryCore =
    unsafe extern "system" fn(riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT;

/// `DStorageSetConfigurationCore`, which takes the wider struct only.
pub type SetConfigurationCore =
    unsafe extern "system" fn(configuration: *const DStorageConfiguration1) -> HRESULT;

/// `DStorageCreateCompressionCodecCore`, which takes what
/// `DStorageCreateCompressionCodec` takes.
pub type CreateCompressionCodecCore = unsafe extern "system" fn(
    format: DStorageCompressionFormat,
    num_threads: u32,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT;

pub const IID_IDSTORAGE_FACTORY: GUID = GUID::from_u128(0x6924_ea0c_c3cd_4826_b10a_f64f_4ed9_27c1);
pub const IID_IDSTORAGE_QUEUE: GUID = GUID::from_u128(0xcfdb_d83f_9e06_4fda_8ea5_6904_2137_f49b);

/// `DSTORAGE_QUEUE_DESC`, whose source type is an enum with `UINT64`
/// underneath and whose priority is one with `INT8` underneath.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DStorageQueueDesc {
    pub source_type: u64,
    pub capacity: u16,
    pub priority: i8,
    pub name: *const c_char,
    pub device: *mut c_void,
}

/// `IDStorageFactory::CreateQueue`, the slot the GPU timer hooks to learn
/// the game's device.
pub type CreateQueue = unsafe extern "system" fn(
    this: *mut c_void,
    desc: *const DStorageQueueDesc,
    riid: *const GUID,
    queue: *mut *mut c_void,
) -> HRESULT;

/// `IDStorageFactory` up to `CreateQueue`.
#[repr(C)]
pub struct IDStorageFactoryVtbl {
    pub unknown: IUnknownVtbl,
    pub create_queue: CreateQueue,
}

const _: () = assert!(size_of::<DStorageQueueDesc>() == 32);
const _: () = assert!(core::mem::offset_of!(DStorageQueueDesc, name) == 16);
const _: () = assert!(core::mem::offset_of!(DStorageQueueDesc, device) == 24);
const _: () = assert!(core::mem::offset_of!(IDStorageFactoryVtbl, create_queue) == 3 * 8);
