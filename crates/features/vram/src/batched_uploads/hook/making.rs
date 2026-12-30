//! Where the game has Direct3D make a texture it loads tile by tile. One of a
//! format the driver places slowly is made in a quick one here, with its own
//! as the one it is read in.

use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use base::header::System;
use engine::com::{self, Owned, vtbl};
use engine::guard::guard;
use engine::patch::Cave;
use engine::patch::code::jump;
use engine::sys::d3d12::{D3d12ResourceDesc, ID3d12DeviceVtbl, IID_ID3D12_RESOURCE};
use engine::sys::win32::{GUID, HRESULT};
use engine::{dxgi, system};
use game::running;

use super::InstallError;
use super::formats::quicker;
use crate::batched_uploads::places::Places;

/// The number of NVIDIA on the PCI bus.
const NVIDIA: u32 = 0x10DE;

/// The one direct instruction the call takes along, `mov rcx,rbx`, which
/// passes the device.
const PASSES_DEVICE: [u8; 3] = [0x48, 0x8B, 0xCB];

/// What the game calls there, `ID3D12Device::CreateReservedResource`.
type Make = unsafe extern "system-unwind" fn(
    device: *mut c_void,
    desc: *const D3d12ResourceDesc,
    state: i32,
    clear: *const c_void,
    riid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT;

/// Whether textures are made in another format on the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kinds {
    /// The card's driver keeps two kinds apart, and Direct3D lets a texture
    /// be read in another format.
    Two,
    /// The card is none of NVIDIA's, whose drivers place every format alike.
    One,
    /// Windows, the driver or Proton does not have what it takes.
    Unable,
}

/// What was found of the device as the first texture was made.
static KINDS: OnceLock<Kinds> = OnceLock::new();

/// The textures made in a quick format, and those Direct3D refused.
static MADE: AtomicU32 = AtomicU32::new(0);
static REFUSED: AtomicU32 = AtomicU32::new(0);

/// Stands where the game has a texture made, once its bytes are checked.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub fn install() -> Result<(), InstallError> {
    let (image, version) = running()?;
    let places = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&[places.make.place()])?;
    let ours: Make = on_make;
    let cave = Cave::with(image, &[&PASSES_DEVICE[..], &jump(ours as usize)].concat())?;
    places.make.call_instead(image, cave.address())?;
    Ok(())
}

/// What was found of the machine, once a texture was asked for, how many were
/// made in a quick format and how many Direct3D refused.
pub fn made() -> (Option<Kinds>, u32, u32) {
    (
        KINDS.get().copied(),
        MADE.load(Ordering::Relaxed),
        REFUSED.load(Ordering::Relaxed),
    )
}

/// The game has a texture made, on whichever thread loads it.
unsafe extern "system-unwind" fn on_make(
    device: *mut c_void,
    desc: *const D3d12ResourceDesc,
    state: i32,
    clear: *const c_void,
    riid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    let quick = guard(None, || {
        // SAFETY: the description the game passes to Direct3D, which lives as long as the call.
        let desc = unsafe { desc.as_ref()? };
        // SAFETY: the id the game passes, which lives as long too.
        let riid = unsafe { riid.as_ref()? };
        let format = quicker_for(desc, state, clear, riid, out)?;
        if *KINDS.get_or_init(|| kinds_of(device)) != Kinds::Two {
            return None;
        }
        let made = make_as(device, desc, format);
        let count = if made.is_some() { &MADE } else { &REFUSED };
        count.fetch_add(1, Ordering::Relaxed);
        made
    });
    if let Some(texture) = quick {
        // SAFETY: the game's own place for the texture, which takes the one reference there is.
        unsafe { out.write(texture.leak()) };
        return 0;
    }
    // SAFETY: the device the game passes, a live ID3D12Device.
    let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the call the game made, with what it passed.
    unsafe { (table.create_reserved_resource)(device, desc, state, clear, riid, out) }
}

/// The texture of `desc` in `format`, which is read in its own as well.
fn make_as(device: *mut c_void, desc: &D3d12ResourceDesc, format: u32) -> Option<Owned> {
    let quick = D3d12ResourceDesc { format, ..*desc };
    com::create_texture_for_formats(device, &quick, &[format, desc.format])
}

fn kinds_of(device: *mut c_void) -> Kinds {
    let vendor = dxgi::vendor_of(com::adapter_luid(device));
    let reads_in_others = com::reads_in_other_formats(device);
    kinds(vendor, &system::system(), reads_in_others)
}

/// Under Wine the way to a texture of another format was never tried.
fn kinds(vendor: Option<u32>, system: &System, reads_in_others: bool) -> Kinds {
    match (vendor, system, reads_in_others) {
        (Some(NVIDIA), System::Windows { .. } | System::Unknown, true) => Kinds::Two,
        (Some(NVIDIA) | None, _, _) => Kinds::Unable,
        (Some(_), _, _) => Kinds::One,
    }
}

/// The quicker format for what the game asks for, where it asks for a plain
/// texture and has a place for it.
fn quicker_for(
    desc: &D3d12ResourceDesc,
    state: i32,
    clear: *const c_void,
    riid: &GUID,
    out: *mut *mut c_void,
) -> Option<u32> {
    let parts = |id: &GUID| (id.data1, id.data2, id.data3, id.data4);
    let is_plain = clear.is_null() && parts(riid) == parts(&IID_ID3D12_RESOURCE);
    if is_plain && !out.is_null() {
        quicker(desc, state)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use engine::software_gpu;
    use engine::sys::d3d12::IID_ID3D12_DEVICE;

    use super::super::formats::tests::asked;
    use super::*;

    #[test]
    fn a_texture_in_a_quick_format_is_the_same_in_all_else() {
        let device = software_gpu::device().unwrap();
        // Windows' own card has had this as long as Windows itself
        assert!(com::reads_in_other_formats(device.as_ptr()));
        for (own, quick) in [(28, 36), (42, 36), (10, 17)] {
            let desc = asked(own);
            let made = make_as(device.as_ptr(), &desc, quick).unwrap();
            let is = com::description(made.as_ptr());
            assert_eq!(is.format, quick);
            assert_eq!(
                (is.width, is.height, is.mip_levels, is.layout, is.flags),
                (2048, 2048, 1, desc.layout, 0)
            );
        }
        // a format of more bits than its own is refused
        assert!(make_as(device.as_ptr(), &asked(28), 17).is_none());
    }

    #[test]
    fn a_card_whose_driver_has_one_kind_gets_what_the_game_asks_for() {
        let device = software_gpu::device().unwrap();
        for (format, state) in [(28, 0xC0), (99, 0xC0)] {
            let mut out = ptr::null_mut();
            let desc = asked(format);
            // SAFETY: a live device, and all it is handed outlives the call.
            let result = unsafe {
                on_make(
                    device.as_ptr(),
                    &raw const desc,
                    state,
                    ptr::null(),
                    &IID_ID3D12_RESOURCE,
                    &raw mut out,
                )
            };
            assert_eq!(result, 0);
            let texture = Owned::from_out(out).unwrap();
            assert_eq!(com::description(texture.as_ptr()).format, format);
        }
        // Windows' own card is Microsoft's
        assert_eq!(made(), (Some(Kinds::One), 0, 0));
    }

    #[test]
    fn only_nvidia_s_cards_have_two_kinds() {
        let windows = System::Windows {
            major: 10,
            minor: 0,
            build: 26_100,
        };
        let wine = System::Wine {
            version: None,
            host: None,
        };
        for (vendor, system, reads_in_others, kind) in [
            (Some(0x10DE), &windows, true, Kinds::Two),
            (Some(0x10DE), &System::Unknown, true, Kinds::Two),
            (Some(0x10DE), &windows, false, Kinds::Unable),
            (Some(0x10DE), &wine, true, Kinds::Unable),
            (Some(0x1002), &windows, true, Kinds::One),
            (Some(0x1002), &wine, true, Kinds::One),
            (Some(0x8086), &windows, false, Kinds::One),
            (None, &windows, true, Kinds::Unable),
        ] {
            let found = kinds(vendor, system, reads_in_others);
            assert_eq!(found, kind, "{vendor:X?} {system:?}");
        }
    }

    #[test]
    fn only_a_plain_texture_is_made_another_way() {
        let own = asked(28);
        let clear = [0_u32; 5];
        let clear = ptr::from_ref(&clear).cast::<c_void>();
        let mut place = ptr::null_mut();
        let place = &raw mut place;
        let resource = &IID_ID3D12_RESOURCE;
        for (clear, riid, out, format) in [
            (ptr::null(), resource, place, Some(36)),
            (clear, resource, place, None),
            (ptr::null(), &IID_ID3D12_DEVICE, place, None),
            // the game may ask whether it could be made alone
            (ptr::null(), resource, ptr::null_mut(), None),
        ] {
            assert_eq!(quicker_for(&own, 0xC0, clear, riid, out), format);
        }
        assert_eq!(quicker_for(&own, 0, ptr::null(), resource, place), None);
    }
}
