//! Points a slot of an object's vtable at a function of the mod's own, which
//! every object of that kind then goes through.

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

use engine::process;
use engine::sys::win32::{PAGE_READWRITE, VirtualProtect};

pub(super) const SLOT_BYTES: usize = size_of::<usize>();

/// Why a slot is as it was.
#[derive(Debug, thiserror::Error)]
pub enum SlotError {
    #[error("the {0} slot holds an address in no loaded module")]
    Outside(&'static str),
    #[error("Windows refused to make the {0} slot writable")]
    Protect(&'static str),
    #[error("the {0} slot could not be read or written")]
    Write(&'static str),
}

/// Points the vtable slot at `slot` at `replacement`, after checking it
/// holds an address inside a loaded module, which `original` keeps before
/// the slot changes. Answers the module's name.
pub(super) fn point(
    slot: usize,
    replacement: usize,
    original: &AtomicPtr<c_void>,
    name: &'static str,
) -> Result<String, SlotError> {
    let mut held = [0; SLOT_BYTES];
    if !process::read_memory(slot, &mut held) {
        return Err(SlotError::Write(name));
    }
    let held = usize::from_le_bytes(held);
    let module = process::module_at(held).ok_or(SlotError::Outside(name))?;
    original.store(ptr::with_exposed_provenance_mut(held), Ordering::Release);
    let mut old = 0;
    // SAFETY: the eight bytes are a vtable slot inside a loaded module, read above.
    let writable = unsafe {
        VirtualProtect(
            ptr::without_provenance(slot),
            SLOT_BYTES,
            PAGE_READWRITE,
            &raw mut old,
        )
    };
    if writable == 0 {
        return Err(SlotError::Protect(name));
    }
    let written = process::write_memory(slot, &replacement.to_le_bytes());
    let mut ignored = 0;
    // SAFETY: puts back the protection read above on the same eight bytes. Where it fails the slot stays writable, which changes nothing it does.
    unsafe {
        VirtualProtect(
            ptr::without_provenance(slot),
            SLOT_BYTES,
            old,
            &raw mut ignored,
        )
    };
    if written {
        Ok(module.name)
    } else {
        Err(SlotError::Write(name))
    }
}
