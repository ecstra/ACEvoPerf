//! Points a function the exe imports at one of the mod's. The exe calls it
//! through a slot in its import table, so the calls of the libraries beside
//! it stay as they are. A slot is only touched where it holds the very
//! function its library exports under that name.

use std::ffi::{CStr, c_void};
use std::ptr;

use acevo_sys::win32::{GetModuleHandleW, GetProcAddress, PAGE_READWRITE, VirtualProtect};

use crate::imports::import_slot;
use crate::patch::Image;
use crate::process;

/// Why an imported function was not taken over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ImportError {
    #[error("the import slot for {0} holds another address than the function")]
    SlotDiffers(&'static str),
    #[error("Windows refused to make the import slot for {0} writable")]
    Protect(&'static str),
    #[error("the import slot for {0} could not be written")]
    Write(&'static str),
}

/// A function the exe imports.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Import {
    name: &'static str,
    slot: usize,
    held: *mut c_void,
}

impl Import {
    /// The import of `function` from `dll`, or nothing where the exe has none.
    pub(crate) fn find(
        image: Image,
        dll: &str,
        function: &'static CStr,
    ) -> Result<Option<Import>, ImportError> {
        let name = function.to_str().unwrap_or_default();
        let read = |rva: u32, len: usize| {
            let mut bytes = vec![0; len];
            image
                .address(usize::try_from(rva).ok()?)
                .filter(|&address| process::read_memory(address, &mut bytes))
                .map(|_| bytes)
        };
        let Some(slot) = import_slot(&read, dll, name) else {
            return Ok(None);
        };
        let slot = usize::try_from(slot)
            .ok()
            .and_then(|slot| image.address(slot))
            .ok_or(ImportError::SlotDiffers(name))?;
        let expected = exported(dll, function).ok_or(ImportError::SlotDiffers(name))?;
        let mut held = [0; size_of::<usize>()];
        if !process::read_memory(slot, &mut held) || usize::from_le_bytes(held) != expected.addr() {
            return Err(ImportError::SlotDiffers(name));
        }
        Ok(Some(Import {
            name,
            slot,
            held: expected,
        }))
    }

    /// The library's own function, which the slot held.
    pub(crate) fn held(&self) -> *mut c_void {
        self.held
    }

    /// Has the exe call `replacement` from now on.
    pub(crate) fn point(&self, replacement: *mut c_void) -> Result<(), ImportError> {
        let mut old = 0;
        // SAFETY: the eight bytes are the exe's import slot found above, inside its loaded image.
        let writable = unsafe {
            VirtualProtect(
                ptr::without_provenance(self.slot),
                size_of::<usize>(),
                PAGE_READWRITE,
                &raw mut old,
            )
        };
        if writable == 0 {
            return Err(ImportError::Protect(self.name));
        }
        let written = process::write_memory(self.slot, &replacement.addr().to_le_bytes());
        let mut ignored = 0;
        // SAFETY: puts back the protection read above on the same eight bytes. Where it fails the slot stays writable, which changes nothing it does.
        unsafe {
            VirtualProtect(
                ptr::without_provenance(self.slot),
                size_of::<usize>(),
                old,
                &raw mut ignored,
            )
        };
        if written {
            Ok(())
        } else {
            Err(ImportError::Write(self.name))
        }
    }
}

/// The address `dll` exports `function` at, where the DLL is loaded.
pub(crate) fn exported(dll: &str, function: &CStr) -> Option<*mut c_void> {
    let wide: Vec<u16> = dll.encode_utf16().chain(Some(0)).collect();
    // SAFETY: the name is a NUL terminated wide string that outlives the call.
    let module = unsafe { GetModuleHandleW(wide.as_ptr()) };
    if module.is_null() {
        return None;
    }
    // SAFETY: the module is loaded, and the name is NUL terminated and outlives the call.
    let address = unsafe { GetProcAddress(module, function.as_ptr().cast()) }?;
    Some(address as *mut c_void)
}
