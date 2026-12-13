//! DirectStorage's configuration structs and the entry points of the game's
//! `dstoragecore.dll`, laid out as `dstorage.h` 1.2 and the game's 1.2.2407
//! core have them.

use core::ffi::c_void;

use windows_sys::core::{BOOL, GUID, HRESULT};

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
