//! Direct3D's own store of finished pipelines, each under a name, which can
//! be written into a file and opened again in another run.

use std::ffi::c_void;
use std::ptr;

use acevo_sys::d3d12::IID_ID3D12_PIPELINE_STATE;
use acevo_sys::d3d12::pipelines::{
    ID3d12Device2Vtbl, ID3d12PipelineLibrary1Vtbl, IID_ID3D12_PIPELINE_LIBRARY1,
};
use acevo_sys::win32::HRESULT;

use super::{Asked, Pipeline};
use crate::gpu_timer::com::{Owned, vtbl};

/// What Direct3D answers where the driver has no libraries, and for one made
/// with another card or driver.
const UNSUPPORTED: u32 = 0x887A_0004;
const ADAPTER_NOT_FOUND: u32 = 0x887E_0001;
const DRIVER_VERSION_MISMATCH: u32 = 0x887E_0002;

/// Why no library was opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LibraryError {
    #[error("the graphics driver has no library for finished shaders")]
    NotSupported,
    #[error("they are of another graphics card")]
    OtherCard,
    #[error("they are of another version of the graphics driver")]
    OtherDriver,
    #[error("Direct3D refused them with {0:#010X}")]
    Refused(u32),
}

/// An open library. Direct3D reads the bytes it was opened with for as long
/// as it lives, so they go after it.
pub struct Library {
    own: Owned,
    device: usize,
    _stored: Vec<u8>,
}

impl Library {
    /// Opens what `serialize` answered in another run, or a new library where
    /// there are no bytes, on the device this pipeline is asked of.
    pub fn open(asked: &Asked, stored: Vec<u8>) -> Result<Library, LibraryError> {
        let device = asked.device.as_ptr();
        let bytes = if stored.is_empty() {
            ptr::null()
        } else {
            stored.as_ptr().cast()
        };
        let mut out = ptr::null_mut();
        // SAFETY: the device is the one the game makes its pipelines with, by the newer interface these calls came before.
        let table = unsafe { vtbl::<ID3d12Device2Vtbl>(device) };
        // SAFETY: the bytes go into the library's own value and live as long as it, and the id and the out pointer outlive the call.
        let result = unsafe {
            (table.create_pipeline_library)(
                device,
                bytes,
                stored.len(),
                &IID_ID3D12_PIPELINE_LIBRARY1,
                &raw mut out,
            )
        };
        // it writes nothing where it refuses
        let own = Owned::from_out(out).ok_or_else(|| refusal(result))?;
        Ok(Library {
            own,
            device: device.addr(),
            _stored: stored,
        })
    }

    fn table(&self) -> &'static ID3d12PipelineLibrary1Vtbl {
        // SAFETY: the library is live and was made through this very interface.
        unsafe { vtbl::<ID3d12PipelineLibrary1Vtbl>(self.own.as_ptr()) }
    }

    /// The pipeline of this name, where there is one that is just what is
    /// asked for.
    pub fn load(&self, name: &str, asked: &Asked) -> Option<Pipeline> {
        if asked.device.as_ptr().addr() != self.device {
            return None;
        }
        let name = wide(name);
        let mut out = ptr::null_mut();
        // SAFETY: the library is live, the name ends with a nought, and the description is the one the game is about to make a pipeline from. All of it outlives the call.
        unsafe {
            (self.table().load_pipeline)(
                self.own.as_ptr(),
                name.as_ptr(),
                &raw const asked.parts,
                &IID_ID3D12_PIPELINE_STATE,
                &raw mut out,
            )
        };
        // it writes nothing where it refuses
        Owned::from_out(out).map(Pipeline)
    }

    /// Puts a pipeline made for what was asked in under this name, and answers
    /// whether it is in there now. A name can be taken only once.
    pub fn store(&self, name: &str, asked: &Asked, pipeline: &Pipeline) -> bool {
        if asked.device.as_ptr().addr() != self.device {
            return false;
        }
        let name = wide(name);
        // SAFETY: the library and the pipeline are live and of the same device, and the name ends with a nought and outlives the call.
        let result = unsafe {
            (self.table().store_pipeline)(self.own.as_ptr(), name.as_ptr(), pipeline.0.as_ptr())
        };
        result >= 0
    }

    /// All that is in there, for a file.
    pub fn serialize(&self) -> Option<Vec<u8>> {
        let library = self.own.as_ptr();
        // SAFETY: the library is live.
        let size = unsafe { (self.table().get_serialized_size)(library) };
        let mut bytes = vec![0_u8; size];
        // SAFETY: as above, and the room is as large as the library asked for.
        let result =
            unsafe { (self.table().serialize)(library, bytes.as_mut_ptr().cast::<c_void>(), size) };
        (result >= 0).then_some(bytes)
    }
}

/// What it means where Direct3D opens no library.
fn refusal(result: HRESULT) -> LibraryError {
    match result.cast_unsigned() {
        UNSUPPORTED => LibraryError::NotSupported,
        ADAPTER_NOT_FOUND => LibraryError::OtherCard,
        DRIVER_VERSION_MISMATCH => LibraryError::OtherDriver,
        other => LibraryError::Refused(other),
    }
}

fn wide(name: &str) -> Vec<u16> {
    name.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::super::sample::Card;
    use super::*;

    fn make(asked: &Asked) -> Pipeline {
        asked.make().unwrap()
    }

    #[test]
    fn a_pipeline_comes_back_in_another_run() {
        let card = Card::new().unwrap();
        let sample = card.sample(0);
        let asked = sample.asked().unwrap();
        let first = Library::open(&asked, Vec::new()).unwrap();
        assert!(first.load("one", &asked).is_none());
        let made = make(&asked);
        assert!(first.store("one", &asked, &made));
        // a name is taken once
        assert!(!first.store("one", &asked, &made));
        let bytes = first.serialize().unwrap();
        drop(first);
        drop(made);
        let second = Library::open(&asked, bytes).unwrap();
        assert!(second.load("one", &asked).is_some());
        assert!(second.load("two", &asked).is_none());
        // and it still goes on from there
        assert!(second.store("two", &asked, &make(&asked)));
        let bytes = second.serialize().unwrap();
        let third = Library::open(&asked, bytes).unwrap();
        assert!(third.load("one", &asked).is_some());
        assert!(third.load("two", &asked).is_some());
    }

    #[test]
    fn a_refusal_says_what_is_wrong() {
        for (result, own) in [
            (0x887A_0004, LibraryError::NotSupported),
            (0x887E_0001, LibraryError::OtherCard),
            (0x887E_0002, LibraryError::OtherDriver),
            (0x8007_0057, LibraryError::Refused(0x8007_0057)),
        ] {
            assert_eq!(refusal(u32::cast_signed(result)), own);
        }
    }

    /// So a name that two pipelines share does no harm.
    #[test]
    fn a_pipeline_that_is_not_what_is_asked_for_is_refused() {
        let card = Card::new().unwrap();
        let sample = card.sample(0);
        let asked = sample.asked().unwrap();
        let library = Library::open(&asked, Vec::new()).unwrap();
        assert!(library.store("one", &asked, &make(&asked)));
        let library = Library::open(&asked, library.serialize().unwrap()).unwrap();
        // its numbers differ, or its root signature alone
        for other in [card.sample(1), card.other(0)] {
            let other = other.asked().unwrap();
            assert!(library.load("one", &other).is_none());
        }
        assert!(library.load("one", &asked).is_some());
    }

    #[test]
    fn bytes_that_are_no_library_are_refused() {
        let card = Card::new().unwrap();
        let sample = card.sample(0);
        let asked = sample.asked().unwrap();
        let error = Library::open(&asked, vec![7; 4096]).err().unwrap();
        assert!(matches!(
            error,
            LibraryError::Refused(_) | LibraryError::OtherCard | LibraryError::OtherDriver
        ));
    }

    #[test]
    fn another_device_gets_nothing_out_of_it_and_puts_nothing_in() {
        let card = Card::new().unwrap();
        let sample = card.sample(0);
        let asked = sample.asked().unwrap();
        let mut library = Library::open(&asked, Vec::new()).unwrap();
        let made = make(&asked);
        assert!(library.store("one", &asked, &made));
        library.device += 1;
        assert!(library.load("one", &asked).is_none());
        assert!(!library.store("two", &asked, &made));
    }
}
