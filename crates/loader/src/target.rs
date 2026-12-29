//! Finds who the game's calls go to. That is the mod, where its DLL stands
//! in the folder `acevoperf` beside the game's exe, and else the game's own
//! `dstoragecore.dll`, called as Microsoft's `dstorage.dll` calls it.

use std::ffi::{CStr, c_void};
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::panic::catch_unwind;
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW};
use windows_sys::core::{GUID, HRESULT};

/// The mod's folder in the game's.
const FOLDER: &str = "acevoperf";

/// `DSTORAGE_CONFIGURATION`, seven numbers of 32 bits.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Configuration([u32; 7]);

/// `DSTORAGE_CONFIGURATION1`, the same with the buffering of files behind.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Configuration1([u32; 8]);

type GetFactory = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;
type SetConfiguration = unsafe extern "system" fn(*const Configuration) -> HRESULT;
type SetConfiguration1 = unsafe extern "system" fn(*const Configuration1) -> HRESULT;
type CreateCodec = unsafe extern "system" fn(u8, u32, *const GUID, *mut *mut c_void) -> HRESULT;

/// A function as Windows hands it back, before it is given its type.
type Raw = unsafe extern "system" fn() -> isize;

/// Why a DLL cannot take the game's calls.
#[derive(Debug, thiserror::Error)]
enum Unfit {
    #[error("could not be loaded, Windows error {0}")]
    Load(u32),
    #[error("has no {}", .0.to_string_lossy())]
    Missing(&'static CStr),
}

/// Whom the game's calls go to, for as long as it runs. DirectStorage may be
/// called from any thread, and so may both of them.
pub(crate) struct Target {
    get_factory: GetFactory,
    /// The core has none. It takes the wider configuration alone.
    set_configuration: Option<SetConfiguration>,
    set_configuration1: SetConfiguration1,
    create_codec: CreateCodec,
}

impl Target {
    /// The mod in this folder of the game, or else the game's core.
    pub(crate) fn find(game: &Path) -> Option<Target> {
        let the_mod = catch_unwind(|| the_mod(game)).unwrap_or_default();
        the_mod.or_else(|| core(&game.join("dstoragecore.dll")).ok())
    }

    /// # Safety
    ///
    /// The pointers are as DirectStorage's `DStorageGetFactory` wants them.
    pub(crate) unsafe fn get_factory(&self, riid: *const GUID, made: *mut *mut c_void) -> HRESULT {
        // SAFETY: the caller's own arguments, as its contract says.
        unsafe { (self.get_factory)(riid, made) }
    }

    /// # Safety
    ///
    /// The pointer is null or at a configuration.
    pub(crate) unsafe fn set_configuration(&self, game: *const Configuration) -> HRESULT {
        if let Some(set) = self.set_configuration {
            // SAFETY: the caller's own argument, as its contract says.
            return unsafe { set(game) };
        }
        if game.is_null() {
            // SAFETY: the core takes a null pointer for its own values.
            return unsafe { (self.set_configuration1)(ptr::null()) };
        }
        // SAFETY: it is not null, so a configuration stands there, as the caller's contract says.
        let Configuration(given) = unsafe { game.read() };
        // files stay buffered as they are
        let mut wide = Configuration1([0; 8]);
        for (field, given) in wide.0.iter_mut().zip(given) {
            *field = given;
        }
        // SAFETY: it lives on this stack for the length of the call.
        unsafe { (self.set_configuration1)(&raw const wide) }
    }

    /// # Safety
    ///
    /// The pointer is null or at a configuration of the wider kind.
    pub(crate) unsafe fn set_configuration1(&self, game: *const Configuration1) -> HRESULT {
        // SAFETY: the caller's own argument, as its contract says.
        unsafe { (self.set_configuration1)(game) }
    }

    /// # Safety
    ///
    /// The pointers are as `DStorageCreateCompressionCodec` wants them.
    pub(crate) unsafe fn create_codec(
        &self,
        format: u8,
        threads: u32,
        riid: *const GUID,
        made: *mut *mut c_void,
    ) -> HRESULT {
        // SAFETY: the caller's own arguments, as its contract says.
        unsafe { (self.create_codec)(format, threads, riid, made) }
    }
}

/// The mod, where it is there. Where it is and cannot be used, its log says
/// why, since the mod itself never gets to.
fn the_mod(game: &Path) -> Option<Target> {
    let own = game.join(FOLDER);
    let dll = own.join("acevoperf.dll");
    if !dll.is_file() {
        return None;
    }
    match stands_in(&dll) {
        Ok(target) => Some(target),
        Err(why) => {
            match tell(&own.join("acevoperf.log"), &why) {
                // where not even that can be written nobody is left to tell
                Ok(()) | Err(_) => None,
            }
        }
    }
}

/// Puts one line behind what the last launch wrote.
fn tell(log: &Path, why: &Unfit) -> io::Result<()> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)?
        .write_all(format!("acevoperf.dll {why}, so the game runs without the mod\n").as_bytes())
}

/// A DLL with the four functions of `dstorage.dll`.
fn stands_in(dll: &Path) -> Result<Target, Unfit> {
    let module = load(dll)?;
    let get_factory = find(module, c"DStorageGetFactory")?;
    let set_configuration = find(module, c"DStorageSetConfiguration")?;
    let set_configuration1 = find(module, c"DStorageSetConfiguration1")?;
    let create_codec = find(module, c"DStorageCreateCompressionCodec")?;
    Ok(Target {
        // SAFETY: a function of this name takes what DirectStorage documents for it.
        get_factory: unsafe { std::mem::transmute::<Raw, GetFactory>(get_factory) },
        set_configuration: Some(
            // SAFETY: as above.
            unsafe { std::mem::transmute::<Raw, SetConfiguration>(set_configuration) },
        ),
        // SAFETY: as above.
        set_configuration1: unsafe {
            std::mem::transmute::<Raw, SetConfiguration1>(set_configuration1)
        },
        // SAFETY: as above.
        create_codec: unsafe { std::mem::transmute::<Raw, CreateCodec>(create_codec) },
    })
}

/// The game's core, whose three functions Microsoft's `dstorage.dll` calls.
fn core(dll: &Path) -> Result<Target, Unfit> {
    let module = load(dll)?;
    let get_factory = find(module, c"DStorageGetFactoryCore")?;
    let set_configuration1 = find(module, c"DStorageSetConfigurationCore")?;
    let create_codec = find(module, c"DStorageCreateCompressionCodecCore")?;
    Ok(Target {
        // SAFETY: it takes what DStorageGetFactory takes, as Microsoft's file calls it.
        get_factory: unsafe { std::mem::transmute::<Raw, GetFactory>(get_factory) },
        set_configuration: None,
        // SAFETY: it takes the wider configuration, as Microsoft's file calls it.
        set_configuration1: unsafe {
            std::mem::transmute::<Raw, SetConfiguration1>(set_configuration1)
        },
        // SAFETY: it takes what DStorageCreateCompressionCodec takes, as Microsoft's file calls it.
        create_codec: unsafe { std::mem::transmute::<Raw, CreateCodec>(create_codec) },
    })
}

/// Loads a DLL by its whole path. It stays for as long as the game runs.
fn load(dll: &Path) -> Result<*mut c_void, Unfit> {
    let path: Vec<u16> = dll.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: the path ends with a nought and outlives the call, and no file handle is passed.
    let module = unsafe { LoadLibraryExW(path.as_ptr(), ptr::null_mut(), 0) };
    if module.is_null() {
        // SAFETY: it only reads this thread's last error.
        return Err(Unfit::Load(unsafe { GetLastError() }));
    }
    Ok(module)
}

fn find(module: *mut c_void, name: &'static CStr) -> Result<Raw, Unfit> {
    // SAFETY: the module stays loaded, and the name ends with a nought.
    unsafe { GetProcAddress(module, name.as_ptr().cast()) }.ok_or(Unfit::Missing(name))
}

#[cfg(test)]
mod tests;
