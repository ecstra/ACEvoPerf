//! The adapters DXGI lists and the video memory the process uses on each.
//! Every function here only calls into DXGI, so a launch of the game with the
//! mod's log proves it, not a unit test.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use crate::sys::d3d12::Luid;
use crate::sys::dxgi::{
    CreateDxgiFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND,
    DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, DxgiAdapterDesc1,
    DxgiQueryVideoMemoryInfo, IDxgiAdapter3Vtbl, IDxgiFactory1Vtbl, IID_IDXGI_ADAPTER3,
    IID_IDXGI_DEVICE, IID_IDXGI_FACTORY1, IUnknownVtbl,
};
use crate::sys::win32::{
    GetLastError, GetProcAddress, HRESULT, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use base::header::Gpu;

/// Why the adapters could not be listed or read.
#[derive(Debug, thiserror::Error)]
pub enum DxgiError {
    #[error("could not load dxgi.dll, Windows error {0}")]
    Load(u32),
    #[error("dxgi.dll has no CreateDXGIFactory1")]
    Missing,
    #[error("{call} failed with {result:#010X}")]
    Call { call: &'static str, result: HRESULT },
}

/// The video memory the process uses in one segment and the budget Windows
/// gives it there, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryInfo {
    pub budget: u64,
    pub used: u64,
}

/// One adapter, held through its `IDXGIAdapter3`, released when dropped.
/// It stays on the thread that listed it, which a raw pointer field keeps
/// it to.
pub struct Adapter {
    this: NonNull<c_void>,
    name: String,
    software: bool,
    vendor: u32,
    luid: Luid,
}

impl Adapter {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_software(&self) -> bool {
        self.software
    }

    /// The adapter itself, live for as long as this is.
    #[cfg(any(test, feature = "software-gpu"))]
    pub fn as_ptr(&self) -> *mut c_void {
        self.this.as_ptr()
    }

    /// The driver's version, the four parts Windows shows for it, where the
    /// driver answers. DXGI hands it out through `CheckInterfaceSupport`.
    pub fn driver_version(&self) -> Option<[u16; 4]> {
        let mut version = 0_i64;
        // SAFETY: the adapter is a live IDXGIAdapter3, and the id and the version outlive the call.
        let result = unsafe {
            (self.vtbl().check_interface_support)(
                self.this.as_ptr(),
                &IID_IDXGI_DEVICE,
                &raw mut version,
            )
        };
        if result < 0 {
            return None;
        }
        let [a1, a2, b1, b2, c1, c2, d1, d2] = version.to_be_bytes();
        Some([
            u16::from_be_bytes([a1, a2]),
            u16::from_be_bytes([b1, b2]),
            u16::from_be_bytes([c1, c2]),
            u16::from_be_bytes([d1, d2]),
        ])
    }

    /// The process's use of the adapter's own video memory.
    pub fn local(&self) -> Result<MemoryInfo, DxgiError> {
        self.query(DXGI_MEMORY_SEGMENT_GROUP_LOCAL)
    }

    /// The process's use of system memory shared with the adapter.
    pub fn non_local(&self) -> Result<MemoryInfo, DxgiError> {
        self.query(DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL)
    }

    fn query(&self, segment_group: u32) -> Result<MemoryInfo, DxgiError> {
        let mut info = DxgiQueryVideoMemoryInfo::default();
        // SAFETY: the adapter is a live IDXGIAdapter3, and the struct lives on this stack for the call.
        let result = unsafe {
            (self.vtbl().query_video_memory_info)(
                self.this.as_ptr(),
                0,
                segment_group,
                &raw mut info,
            )
        };
        if result < 0 {
            return Err(DxgiError::Call {
                call: "QueryVideoMemoryInfo",
                result,
            });
        }
        Ok(MemoryInfo {
            budget: info.budget,
            used: info.current_usage,
        })
    }

    fn vtbl(&self) -> &IDxgiAdapter3Vtbl {
        vtable(self.this)
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        release(self.this);
    }
}

/// Every hardware GPU for the log's header, with its driver and its budget,
/// each of those unknown where the driver does not answer.
pub fn gpus() -> Result<Vec<Gpu>, DxgiError> {
    Ok(adapters()?
        .iter()
        .filter(|adapter| !adapter.is_software())
        .map(|adapter| Gpu {
            name: adapter.name().to_owned(),
            driver: adapter.driver_version(),
            budget_mb: adapter.local().ok().map(|info| info.budget / (1024 * 1024)),
        })
        .collect())
}

/// Who made the adapter with this id, by the number each maker has on the PCI
/// bus, where DXGI lists it.
pub fn vendor_of(luid: Luid) -> Option<u32> {
    let all = adapters().ok()?;
    let own = all.iter().find(|adapter| adapter.luid == luid)?;
    Some(own.vendor)
}

/// Every adapter DXGI lists that offers `IDXGIAdapter3`.
pub fn adapters() -> Result<Vec<Adapter>, DxgiError> {
    let create = create_factory_entry()?;
    let mut factory = ptr::null_mut();
    // SAFETY: CreateDXGIFactory1 takes an interface id and a place for the factory, both valid for the call.
    let result = unsafe { create(&IID_IDXGI_FACTORY1, &raw mut factory) };
    let factory = NonNull::new(factory)
        .filter(|_| result >= 0)
        .ok_or(DxgiError::Call {
            call: "CreateDXGIFactory1",
            result,
        })?;
    let listed = list(factory);
    release(factory);
    listed
}

fn list(factory: NonNull<c_void>) -> Result<Vec<Adapter>, DxgiError> {
    let vtbl: &IDxgiFactory1Vtbl = vtable(factory);
    let mut adapters = Vec::new();
    for index in 0_u32.. {
        let mut enumerated = ptr::null_mut();
        // SAFETY: the factory is live and the out pointer lives on this stack for the call.
        let result = unsafe { (vtbl.enum_adapters1)(factory.as_ptr(), index, &raw mut enumerated) };
        if result == DXGI_ERROR_NOT_FOUND {
            break;
        }
        let Some(enumerated) = NonNull::new(enumerated).filter(|_| result >= 0) else {
            return Err(DxgiError::Call {
                call: "EnumAdapters1",
                result,
            });
        };
        let newest = query_newest(enumerated);
        release(enumerated);
        if let Some(this) = newest {
            adapters.push(describe(this)?);
        }
    }
    Ok(adapters)
}

/// The adapter's `IDXGIAdapter3`, where it offers one.
fn query_newest(enumerated: NonNull<c_void>) -> Option<NonNull<c_void>> {
    let mut newest = ptr::null_mut();
    let unknown: &IUnknownVtbl = vtable(enumerated);
    // SAFETY: the adapter is live, and the interface id and out pointer outlive the call.
    let result = unsafe {
        (unknown.query_interface)(enumerated.as_ptr(), &IID_IDXGI_ADAPTER3, &raw mut newest)
    };
    NonNull::new(newest).filter(|_| result >= 0)
}

fn describe(this: NonNull<c_void>) -> Result<Adapter, DxgiError> {
    let mut adapter = Adapter {
        this,
        name: String::new(),
        software: false,
        vendor: 0,
        luid: Luid::default(),
    };
    let mut desc = DxgiAdapterDesc1::ZEROED;
    // SAFETY: the adapter is a live IDXGIAdapter3, and the struct lives on this stack for the call.
    let result = unsafe { (adapter.vtbl().get_desc1)(this.as_ptr(), &raw mut desc) };
    if result < 0 {
        return Err(DxgiError::Call {
            call: "GetDesc1",
            result,
        });
    }
    let length = desc
        .description
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(desc.description.len());
    adapter.name = String::from_utf16_lossy(desc.description.get(..length).unwrap_or_default());
    adapter.software = desc.flags & DXGI_ADAPTER_FLAG_SOFTWARE != 0;
    adapter.vendor = desc.vendor_id;
    adapter.luid = Luid {
        low: desc.adapter_luid_low,
        high: desc.adapter_luid_high,
    };
    Ok(adapter)
}

fn create_factory_entry() -> Result<CreateDxgiFactory1, DxgiError> {
    let name: Vec<u16> = "dxgi.dll".encode_utf16().chain(Some(0)).collect();
    // SAFETY: the name is a NUL terminated wide string that outlives the call, and no file handle is passed.
    let module =
        unsafe { LoadLibraryExW(name.as_ptr(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if module.is_null() {
        // SAFETY: GetLastError only reads this thread's last error code.
        return Err(DxgiError::Load(unsafe { GetLastError() }));
    }
    // SAFETY: the module is loaded, and the name is NUL terminated and outlives the call.
    let entry = unsafe { GetProcAddress(module, c"CreateDXGIFactory1".as_ptr().cast()) }
        .ok_or(DxgiError::Missing)?;
    // SAFETY: CreateDXGIFactory1 takes an interface id and a place for the factory, as dxgi.h declares it.
    Ok(unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, CreateDxgiFactory1>(entry)
    })
}

/// The vtable of a live COM object, read as `T`, which the caller names to
/// match the interface the pointer was handed out for or one it derives from.
fn vtable<'a, T>(this: NonNull<c_void>) -> &'a T {
    // SAFETY: a COM object starts with its vtable pointer.
    let table = unsafe { this.as_ptr().cast::<*const T>().read() };
    // SAFETY: the object's DLL keeps its vtable in place for as long as the object lives.
    unsafe { &*table }
}

fn release(this: NonNull<c_void>) {
    let unknown: &IUnknownVtbl = vtable(this);
    // SAFETY: the pointer holds one reference the caller owns and gives up here.
    unsafe { (unknown.release)(this.as_ptr()) };
}
