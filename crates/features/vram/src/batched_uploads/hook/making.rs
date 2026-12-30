//! Where the game has Direct3D make a texture it loads tile by tile. One of a
//! format the driver places slowly is made in a quick one here, with its own
//! as the one it is read in. That is done only for a texture the game never
//! copies, which its name says, and the name is known a few calls before.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::{ptr, slice};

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
use crate::batched_uploads::names::is_never_copied;
use crate::batched_uploads::places::{NAME_IN_PLACE, NAME_LENGTH, NAME_ROOM, Places};

/// The number of NVIDIA on the PCI bus.
const NVIDIA: u32 = 0x10DE;

/// The most letters a name is read for.
const LONGEST: usize = 1_024;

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

/// Makes a texture of a file's in the room at `texture`. The mod reads the
/// name alone and hands everything on as it came. It may throw, and an
/// exception of its own passes through the mod's frame to the game's handler.
type Named = unsafe extern "system-unwind" fn(
    texture: usize,
    name: usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> usize;

/// The game's own, set before any call reaches the mod.
static NAMED: OnceLock<Named> = OnceLock::new();

thread_local! {
    /// Whether this thread is making a texture that nothing copies.
    static IS_NEVER_COPIED: Cell<bool> = const { Cell::new(false) };
}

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
    let [thunk, function] = places.named.places();
    image.check(&[places.make.place(), thunk, function, places.name])?;
    let named = image.at(places.named.function)?;
    // SAFETY: the start of the game's function, whose bytes checked above and those of its callers show these fifteen values.
    let named = unsafe { std::mem::transmute::<usize, Named>(named) };
    if NAMED.set(named).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Named = on_named;
    places.named.go_to_ours(image, ours as usize)?;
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

/// A thread of the game's makes a texture of a file's.
unsafe extern "system-unwind" fn on_named(
    texture: usize,
    name: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
    a8: usize,
    a9: usize,
    a10: usize,
    a11: usize,
    a12: usize,
    a13: usize,
    a14: usize,
    a15: usize,
) -> usize {
    let Some(named) = NAMED.get() else {
        return texture;
    };
    let is_so = guard(false, || {
        // SAFETY: the name the game passes, which its function is about to read at the same places.
        unsafe { letters(name) }.is_some_and(is_never_copied)
    });
    IS_NEVER_COPIED.set(is_so);
    // SAFETY: the game's own function with all the game passed.
    let answer = unsafe {
        named(
            texture, name, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15,
        )
    };
    IS_NEVER_COPIED.set(false);
    answer
}

/// The letters of a name of the game's, or nothing where it has none or too
/// many to be a path.
///
/// # Safety
/// `name` is a string of the game's, which stays as it is for as long as the
/// letters are used.
unsafe fn letters<'a>(name: usize) -> Option<&'a [u8]> {
    let word = |at: usize| {
        let word = ptr::with_exposed_provenance::<usize>(name.checked_add(at)?);
        // SAFETY: a string of the game's has these words, as the caller says.
        Some(unsafe { word.read() })
    };
    if name == 0 {
        return None;
    }
    let length = word(NAME_LENGTH)?;
    if length == 0 || length > LONGEST {
        return None;
    }
    let letters = if word(NAME_ROOM)? > NAME_IN_PLACE {
        word(0)?
    } else {
        name
    };
    if letters == 0 {
        return None;
    }
    // SAFETY: the string's own letters, as many as it says it has.
    Some(unsafe { slice::from_raw_parts(ptr::with_exposed_provenance(letters), length) })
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
        if !IS_NEVER_COPIED.get() {
            return None;
        }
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
        for (format, state, is_never_copied) in
            [(28, 0xC0, false), (28, 0xC0, true), (99, 0xC0, true)]
        {
            IS_NEVER_COPIED.set(is_never_copied);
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
            // the card is not even looked up for a texture the game may copy
            assert_eq!(KINDS.get().is_some(), is_never_copied);
        }
        // Windows' own card is Microsoft's
        assert_eq!(made(), (Some(Kinds::One), 0, 0));
    }

    /// A string as the game keeps one, with its letters in place or elsewhere.
    fn string(text: &str, length: usize) -> [usize; 4] {
        let mut words = [0, 0, length, text.len().max(NAME_IN_PLACE)];
        if text.len() > NAME_IN_PLACE {
            words[0] = text.as_ptr().expose_provenance();
        } else {
            let mut place = [0; 16];
            place[..text.len()].copy_from_slice(text.as_bytes());
            let (low, high) = place.split_at(8);
            words[0] = usize::from_le_bytes(low.try_into().unwrap());
            words[1] = usize::from_le_bytes(high.try_into().unwrap());
        }
        words
    }

    fn address(string: &[usize; 4]) -> usize {
        ptr::from_ref(string).expose_provenance()
    }

    #[test]
    fn a_name_is_read_where_its_letters_lie() {
        let long = r"content\tracks\eifel\generated\terrain\splatmap_0_0.texture";
        let fifteen = "fifteen_letters";
        for text in [long, fifteen, "sixteen__letters", "a"] {
            let name = string(text, text.len());
            // SAFETY: a string laid out like the game's, which outlives the letters.
            let read = unsafe { letters(address(&name)) };
            assert_eq!(read, Some(text.as_bytes()));
        }
        let longest = "a".repeat(LONGEST);
        for (length, is_read) in [(0, false), (LONGEST, true), (LONGEST + 1, false)] {
            let name = string(&longest, length);
            // SAFETY: as above, and what is too long is not read.
            let read = unsafe { letters(address(&name)) };
            assert_eq!(read.map(<[u8]>::len), is_read.then_some(length));
        }
        let nowhere = [0, 0, 20, 31];
        for name in [address(&nowhere), 0] {
            // SAFETY: neither has letters to be read.
            assert_eq!(unsafe { letters(name) }, None);
        }
    }

    /// Stands in for the game's function, and answers all it was handed and
    /// whether the texture was one that is never copied.
    unsafe extern "system-unwind" fn game_s_own(
        texture: usize,
        _name: usize,
        a3: usize,
        a4: usize,
        a5: usize,
        a6: usize,
        a7: usize,
        a8: usize,
        a9: usize,
        a10: usize,
        a11: usize,
        a12: usize,
        a13: usize,
        a14: usize,
        a15: usize,
    ) -> usize {
        let digits = [
            texture, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15,
        ];
        let all = digits.iter().fold(0, |all, digit| all * 16 + digit);
        all * 2 + usize::from(IS_NEVER_COPIED.get())
    }

    #[test]
    fn only_while_such_a_texture_is_made_may_its_format_change() {
        NAMED.set(game_s_own).unwrap();
        for (path, is_so) in [
            (
                r"content\cars\a\generated\windshield\bakedNormals.texture",
                1,
            ),
            (r"content\cars\a\displays\images\overlay.texture", 0),
        ] {
            let name = string(path, path.len());
            // SAFETY: a string laid out like the game's, and a function that takes any numbers.
            let answer = unsafe {
                on_named(
                    1,
                    address(&name),
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    9,
                    10,
                    11,
                    12,
                    13,
                    14,
                    15,
                )
            };
            assert_eq!(answer, 0x0013_4567_89AB_CDEF * 2 + is_so, "{path}");
            assert!(!IS_NEVER_COPIED.get());
        }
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
