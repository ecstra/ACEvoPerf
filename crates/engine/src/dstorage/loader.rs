//! Loads the game's `dstoragecore.dll` and resolves its entry points. Every
//! function here only calls into Windows or the core, so a launch of the game
//! with the mod's log proves it, not a unit test.

use std::ffi::{CStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use crate::sys::dstorage::{
    CreateCompressionCodecCore, DStorageCompressionFormat, DStorageConfiguration,
    DStorageConfiguration1, GetFactoryCore, SetConfigurationCore,
};
use crate::sys::win32::{GUID, GetLastError, GetProcAddress, HMODULE, HRESULT, LoadLibraryExW};

use super::widen;

/// Why the game's core could not be used.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("could not load dstoragecore.dll from the game folder, Windows error {0}")]
    Load(u32),
    #[error("the game's dstoragecore.dll has no {0}")]
    Missing(&'static str),
}

/// The game's own DirectStorage core and its entry points. It is loaded once
/// and never freed, since the game holds the same module for its whole life.
///
/// The game calls DirectStorage from several threads, and the core's entry
/// points are free threaded, so a `Core` is shared across them as it is.
pub struct Core {
    get_factory: GetFactoryCore,
    set_configuration: SetConfigurationCore,
    create_compression_codec: CreateCompressionCodecCore,
    sdk_version: Option<u32>,
}

/// An entry point as `GetProcAddress` hands it back, before it is given its type.
type RawEntry = unsafe extern "system" fn() -> isize;

impl Core {
    /// Loads `dstoragecore.dll` from the game folder, which hands back the
    /// module the game has already loaded under that name, and resolves the
    /// three entry points the forwarder's exports call.
    pub fn load(game_folder: &Path) -> Result<Core, CoreError> {
        let path: Vec<u16> = game_folder
            .join("dstoragecore.dll")
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();
        // SAFETY: the path is a NUL terminated wide string that outlives the call, and no file handle is passed.
        let module = unsafe { LoadLibraryExW(path.as_ptr(), ptr::null_mut(), 0) };
        if module.is_null() {
            // SAFETY: GetLastError only reads this thread's last error code.
            return Err(CoreError::Load(unsafe { GetLastError() }));
        }

        let raw = find(module, c"DStorageGetFactoryCore")
            .ok_or(CoreError::Missing("DStorageGetFactoryCore"))?;
        // SAFETY: DStorageGetFactoryCore takes what DStorageGetFactory takes, as Microsoft's forwarder calls it.
        let get_factory = unsafe { std::mem::transmute::<RawEntry, GetFactoryCore>(raw) };

        let raw = find(module, c"DStorageSetConfigurationCore")
            .ok_or(CoreError::Missing("DStorageSetConfigurationCore"))?;
        // SAFETY: DStorageSetConfigurationCore takes a DSTORAGE_CONFIGURATION1, as Microsoft's forwarder calls it.
        let set_configuration =
            unsafe { std::mem::transmute::<RawEntry, SetConfigurationCore>(raw) };

        let raw = find(module, c"DStorageCreateCompressionCodecCore")
            .ok_or(CoreError::Missing("DStorageCreateCompressionCodecCore"))?;
        // SAFETY: DStorageCreateCompressionCodecCore takes what DStorageCreateCompressionCodec takes.
        let create_compression_codec =
            unsafe { std::mem::transmute::<RawEntry, CreateCompressionCodecCore>(raw) };

        let sdk_version = find(module, c"DStorageSDKVersion").map(|raw| {
            let version = raw as usize as *const u32;
            // SAFETY: DStorageSDKVersion is a UINT32 the core exports as data and never moves.
            unsafe { version.read() }
        });

        Ok(Core {
            get_factory,
            set_configuration,
            create_compression_codec,
            sdk_version,
        })
    }

    /// The version the core reports in `DStorageSDKVersion`, where it exports one.
    pub fn sdk_version(&self) -> Option<u32> {
        self.sdk_version
    }

    /// Hands the game's `DStorageGetFactory` call to the core.
    ///
    /// # Safety
    ///
    /// `riid` and `ppv` are the game's own arguments, valid as DirectStorage
    /// documents them for `DStorageGetFactory`.
    pub unsafe fn get_factory(&self, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
        // SAFETY: the caller hands on the game's own arguments, which the core takes as they are.
        unsafe { (self.get_factory)(riid, ppv) }
    }

    /// Hands the game's `DStorageSetConfiguration` call to the core, widened
    /// to the struct the core takes. A null pointer goes on as null.
    ///
    /// # Safety
    ///
    /// `configuration` is null or points at the game's `DSTORAGE_CONFIGURATION`.
    pub unsafe fn set_configuration(&self, configuration: *const DStorageConfiguration) -> HRESULT {
        if configuration.is_null() {
            // SAFETY: the core is handed the same null the game passed.
            return unsafe { (self.set_configuration)(ptr::null()) };
        }
        // SAFETY: the caller's pointer is not null and points at the game's struct.
        let game = unsafe { configuration.read() };
        let wide = widen(&game);
        // SAFETY: the widened struct lives on this stack for the whole call.
        unsafe { (self.set_configuration)(&raw const wide) }
    }

    /// Hands the game's `DStorageSetConfiguration1` call to the core unchanged.
    ///
    /// # Safety
    ///
    /// `configuration` is the game's own argument to `DStorageSetConfiguration1`.
    pub unsafe fn set_configuration1(
        &self,
        configuration: *const DStorageConfiguration1,
    ) -> HRESULT {
        // SAFETY: the caller hands on the game's own argument, which the core takes as it is.
        unsafe { (self.set_configuration)(configuration) }
    }

    /// Hands the core a configuration of the mod's own, which takes effect
    /// where it comes before the game's first factory call.
    pub fn configure(&self, configuration: &DStorageConfiguration1) -> HRESULT {
        // SAFETY: the configuration is a live struct of the mod's own for the length of the call, and the core only reads it.
        unsafe { (self.set_configuration)(configuration) }
    }

    /// Hands the game's `DStorageCreateCompressionCodec` call to the core.
    ///
    /// # Safety
    ///
    /// `riid` and `ppv` are the game's own arguments, valid as DirectStorage
    /// documents them for `DStorageCreateCompressionCodec`.
    pub unsafe fn create_compression_codec(
        &self,
        format: DStorageCompressionFormat,
        num_threads: u32,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT {
        // SAFETY: the caller hands on the game's own arguments, which the core takes as they are.
        unsafe { (self.create_compression_codec)(format, num_threads, riid, ppv) }
    }
}

/// Finds an export of `module` by name.
fn find(module: HMODULE, name: &CStr) -> Option<RawEntry> {
    // SAFETY: the module is loaded and stays loaded, and the name is NUL terminated and outlives the call.
    unsafe { GetProcAddress(module, name.as_ptr().cast()) }
}
