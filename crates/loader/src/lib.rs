//! The `dstorage.dll` the game loads. Microsoft's own does nothing but hand
//! each call to `dstoragecore.dll`, and so does this one, but for one look
//! beside the game's exe. Where the mod stands in the folder `acevoperf` there,
//! it gets the calls. Without that folder the game runs as if there had never
//! been a mod, so deleting it is all it takes to be rid of it.
//!
//! It knows nothing of the mod but the four functions both have, so it stays
//! as it is when the mod changes. It looks at the first call and never in
//! `DllMain`, which this DLL does not define.

#![expect(
    unsafe_code,
    reason = "the four functions the game calls, handed on to another DLL"
)]

mod target;

use std::ffi::c_void;
use std::panic::catch_unwind;
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::E_FAIL;
use windows_sys::core::{GUID, HRESULT};

use crate::target::{Configuration, Configuration1, Target};

/// Whom the calls go to, found by whichever comes first.
static TARGET: OnceLock<Option<Target>> = OnceLock::new();

fn target() -> Option<&'static Target> {
    catch_unwind(|| TARGET.get_or_init(look).as_ref()).unwrap_or_default()
}

fn look() -> Option<Target> {
    let exe = std::env::current_exe().ok()?;
    Target::find(exe.parent()?)
}

/// # Safety
///
/// The game passes what DirectStorage documents for this function.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DStorageGetFactory(
    riid: *const GUID,
    made: *mut *mut c_void,
) -> HRESULT {
    match target() {
        // SAFETY: the game's own arguments, handed on as they came.
        Some(target) => unsafe { target.get_factory(riid, made) },
        None => E_FAIL,
    }
}

/// # Safety
///
/// The game passes what DirectStorage documents for this function.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DStorageSetConfiguration(
    configuration: *const Configuration,
) -> HRESULT {
    match target() {
        // SAFETY: the game's own argument, handed on as it came.
        Some(target) => unsafe { target.set_configuration(configuration) },
        None => E_FAIL,
    }
}

/// # Safety
///
/// The game passes what DirectStorage documents for this function.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DStorageSetConfiguration1(
    configuration: *const Configuration1,
) -> HRESULT {
    match target() {
        // SAFETY: the game's own argument, handed on as it came.
        Some(target) => unsafe { target.set_configuration1(configuration) },
        None => E_FAIL,
    }
}

/// # Safety
///
/// The game passes what DirectStorage documents for this function.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DStorageCreateCompressionCodec(
    format: u8,
    threads: u32,
    riid: *const GUID,
    made: *mut *mut c_void,
) -> HRESULT {
    match target() {
        // SAFETY: the game's own arguments, handed on as they came.
        Some(target) => unsafe { target.create_codec(format, threads, riid, made) },
        None => E_FAIL,
    }
}
