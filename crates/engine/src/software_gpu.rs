//! Runs a compute shader on the software graphics card every Windows has,
//! so a test can run the very shader the mod hands to the game, on any
//! machine. Only the tests of a crate with a shader turn this module on.

use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

use crate::sys::d3d12::{
    CreateDevice, D3D_FEATURE_LEVEL_11_0, D3D_ROOT_SIGNATURE_VERSION_1,
    D3D12_COMMAND_LIST_TYPE_COMPUTE, D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
    D3D12_DESCRIPTOR_RANGE_TYPE_SRV, D3D12_HEAP_TYPE_CUSTOM, D3D12_MEMORY_POOL_L0,
    D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON,
    D3D12_ROOT_PARAMETER_TYPE_CBV, D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
    D3D12_ROOT_PARAMETER_TYPE_SRV, D3D12_ROOT_PARAMETER_TYPE_UAV, D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
    D3D12_TEXTURE_LAYOUT_UNKNOWN, D3d12ComputePipelineStateDesc, D3d12DescriptorRange,
    D3d12HeapProperties, D3d12ResourceDesc, D3d12RootDescriptor, D3d12RootDescriptorTable,
    D3d12RootParameter, D3d12RootParameterBinding, D3d12RootSignatureDesc, D3d12ShaderBytecode,
    DXGI_FORMAT_R32_FLOAT, DxgiSampleDesc, GetDebugInterface, ID3d12CommandQueueVtbl,
    ID3d12DebugVtbl, ID3d12DeviceVtbl, ID3d12GraphicsCommandListVtbl, ID3d12ResourceVtbl,
    ID3dBlobVtbl, IID_ID3D12_DEBUG, IID_ID3D12_DEVICE, IID_ID3D12_PIPELINE_STATE,
    IID_ID3D12_RESOURCE, IID_ID3D12_ROOT_SIGNATURE, SerializeRootSignature,
};
use crate::sys::win32::{GetProcAddress, HRESULT, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};

use crate::com::{self, Heap, Owned, vtbl};
use crate::dxgi::{self, Adapter, DxgiError};

pub mod painter;
pub mod samples;

/// How long one run may take before it counts as hung.
const LONGEST_RUN: Duration = Duration::from_secs(30);

/// Why a shader did not run.
#[derive(Debug, thiserror::Error)]
pub enum SoftwareGpuError {
    #[error(transparent)]
    Dxgi(#[from] DxgiError),
    #[error("Windows lists no software graphics card")]
    NoCard,
    #[error("d3d12.dll has no {0}")]
    Missing(&'static str),
    #[error("{call} failed with {result:#010X}")]
    Call { call: &'static str, result: HRESULT },
    #[error("{0} failed")]
    Failed(&'static str),
    #[error("the shader did not finish in {} s", LONGEST_RUN.as_secs())]
    TookTooLong,
    #[error("Direct3D's own checks found a wrong call, {0}")]
    Wrong(String),
}

/// The registers a shader reads and writes, all in space 0.
#[derive(Clone, Copy)]
pub struct Layout<'a> {
    pub constants: u32,
    pub buffers: &'a [u32],
    pub texture: u32,
    pub outputs: &'a [u32],
}

/// A texture of one float per texel with all its levels, the finest first,
/// each row by row.
#[derive(Clone, Copy)]
pub struct Texture<'a> {
    pub width: u32,
    pub height: u32,
    pub levels: &'a [Vec<f32>],
}

/// What one run reads, in the order of its layout, and the bytes each of
/// its outputs holds, which start as zeros.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    pub constants: &'a [u8],
    pub buffers: &'a [&'a [u8]],
    pub texture: Texture<'a>,
    pub outputs: &'a [usize],
}

/// A shader ready to run on the software graphics card.
pub struct Program {
    device: Owned,
    queue: Owned,
    signature: Owned,
    pipeline: Owned,
}

impl Program {
    /// Makes a pipeline of the compiled `shader`, whose registers `layout`
    /// names. Direct3D refuses one that reads a register not named there.
    pub fn new(shader: &[u8], layout: Layout) -> Result<Program, SoftwareGpuError> {
        let device = checked_device()?;
        let queue = com::create_queue(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_COMPUTE)
            .ok_or(SoftwareGpuError::Failed("CreateCommandQueue"))?;
        let signature = root_signature(&device, layout)?;
        let pipeline = compute_pipeline(&device, &signature, shader)?;
        Ok(Program {
            device,
            queue,
            signature,
            pipeline,
        })
    }

    /// Runs `groups` groups of the shader and answers what it wrote into
    /// each output.
    pub fn run(&self, groups: u32, inputs: Inputs) -> Result<Vec<Vec<u8>>, SoftwareGpuError> {
        let constants = self.buffer(inputs.constants, inputs.constants.len())?;
        let buffers = inputs
            .buffers
            .iter()
            .map(|bytes| self.buffer(bytes, bytes.len()))
            .collect::<Result<Vec<_>, _>>()?;
        let outputs = inputs
            .outputs
            .iter()
            .map(|&length| self.buffer(&[], length))
            .collect::<Result<Vec<_>, _>>()?;
        let texture = self.texture(inputs.texture)?;
        let heap = self.descriptor_heap(&texture)?;

        let allocator =
            com::create_allocator(self.device.as_ptr(), D3D12_COMMAND_LIST_TYPE_COMPUTE)
                .ok_or(SoftwareGpuError::Failed("CreateCommandAllocator"))?;
        let list = com::create_list(
            self.device.as_ptr(),
            D3D12_COMMAND_LIST_TYPE_COMPUTE,
            allocator.as_ptr(),
        )
        .ok_or(SoftwareGpuError::Failed("CreateCommandList"))?;
        let raw = list.as_ptr();
        // SAFETY: the list is a live ID3D12GraphicsCommandList.
        let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(raw) };
        // SAFETY: the list is closed and new, and its allocator records nothing else.
        let result = unsafe { (table.reset)(raw, allocator.as_ptr(), self.pipeline.as_ptr()) };
        answered("Reset", result)?;
        // SAFETY: the signature is the one the pipeline was made with.
        unsafe { (table.set_compute_root_signature)(raw, self.signature.as_ptr()) };
        let heaps = heap.object.as_ptr();
        // SAFETY: one live heap a shader may see, whose array of one outlives the call.
        unsafe { (table.set_descriptor_heaps)(raw, 1, &raw const heaps) };
        // SAFETY: parameter 0 of the signature is the constants.
        unsafe { (table.set_compute_root_constant_buffer_view)(raw, 0, constants.address) };
        // SAFETY: parameter 1 of the signature is the texture's table of one descriptor.
        unsafe { (table.set_compute_root_descriptor_table)(raw, 1, heap.gpu_start) };
        for (parameter, buffer) in (2..).zip(&buffers) {
            // SAFETY: the signature's next parameters are the buffers, in this order.
            unsafe { (table.set_compute_root_shader_resource_view)(raw, parameter, buffer.address) }
        }
        for (parameter, output) in (2..)
            .zip(buffers.iter().chain(&outputs))
            .skip(buffers.len())
        {
            // SAFETY: the signature's last parameters are the outputs, in this order, and each allows unordered access.
            unsafe {
                (table.set_compute_root_unordered_access_view)(raw, parameter, output.address);
            }
        }
        // SAFETY: everything the shader reads and writes is bound and lives until the fence is reached.
        unsafe { (table.dispatch)(raw, groups, 1, 1) };
        // SAFETY: the list is recording.
        let result = unsafe { (table.close)(raw) };
        answered("Close", result)?;
        self.execute(raw)?;
        Ok(outputs.iter().map(Buffer::bytes).collect())
    }

    /// Runs the list and waits for its end.
    fn execute(&self, list: *mut c_void) -> Result<(), SoftwareGpuError> {
        execute(&self.device, &self.queue, &[list])
    }

    fn buffer(&self, bytes: &[u8], length: usize) -> Result<Buffer, SoftwareGpuError> {
        buffer(&self.device, bytes, length)
    }

    fn texture(&self, texture: Texture) -> Result<Owned, SoftwareGpuError> {
        let Ok(levels) = u16::try_from(texture.levels.len()) else {
            return Err(SoftwareGpuError::Failed("counting the texture's levels"));
        };
        let object = self.resource(&D3d12ResourceDesc {
            dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            width: u64::from(texture.width),
            height: texture.height,
            depth_or_array_size: 1,
            mip_levels: levels,
            format: DXGI_FORMAT_R32_FLOAT,
            sample_desc: ONE_SAMPLE,
            layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            ..D3d12ResourceDesc::default()
        })?;
        for (level, texels) in (0_u32..).zip(texture.levels) {
            let width = (texture.width >> level).max(1);
            let height = (texture.height >> level).max(1);
            let bytes: Vec<u8> = texels
                .iter()
                .flat_map(|texel| texel.to_le_bytes())
                .collect();
            write_level(&object, level, (width, height), &bytes)?;
        }
        Ok(object)
    }

    fn resource(&self, desc: &D3d12ResourceDesc) -> Result<Owned, SoftwareGpuError> {
        resource(&self.device, desc)
    }

    /// A heap a shader may see, with the texture's one descriptor.
    fn descriptor_heap(&self, texture: &Owned) -> Result<Heap, SoftwareGpuError> {
        let heap = com::create_shader_heap(self.device.as_ptr(), 1)
            .ok_or(SoftwareGpuError::Failed("CreateDescriptorHeap"))?;
        // SAFETY: the device is a live ID3D12Device.
        let table = unsafe { vtbl::<ID3d12DeviceVtbl>(self.device.as_ptr()) };
        // SAFETY: the place is the heap's first descriptor, and no description asks for the whole texture in its own format.
        unsafe {
            (table.create_shader_resource_view)(
                self.device.as_ptr(),
                texture.as_ptr(),
                ptr::null(),
                heap.cpu_start,
            );
        }
        Ok(heap)
    }
}

/// A pipeline of the compiled `shader`, whose registers the signature names.
fn compute_pipeline(
    device: &Owned,
    signature: &Owned,
    shader: &[u8],
) -> Result<Owned, SoftwareGpuError> {
    let desc = D3d12ComputePipelineStateDesc {
        root_signature: signature.as_ptr(),
        shader: D3d12ShaderBytecode {
            bytes: shader.as_ptr().cast(),
            length: shader.len(),
        },
        node_mask: 0,
        cached: D3d12ShaderBytecode {
            bytes: ptr::null(),
            length: 0,
        },
        flags: 0,
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device.as_ptr()) };
    // SAFETY: the description, the shader it names, the id and the out pointer outlive the call.
    let result = unsafe {
        (table.create_compute_pipeline_state)(
            device.as_ptr(),
            &raw const desc,
            &IID_ID3D12_PIPELINE_STATE,
            &raw mut out,
        )
    };
    made("CreateComputePipelineState", result, out)
}

/// A buffer of at least `length` bytes that starts with `bytes`, the rest of
/// it zeros.
pub fn buffer(device: &Owned, bytes: &[u8], length: usize) -> Result<Buffer, SoftwareGpuError> {
    // constants are read in rows of 16 bytes, and an empty buffer is not allowed
    let room = length.max(1).next_multiple_of(256);
    let desc = D3d12ResourceDesc {
        dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        width: room as u64,
        height: 1,
        depth_or_array_size: 1,
        mip_levels: 1,
        sample_desc: ONE_SAMPLE,
        layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..D3d12ResourceDesc::default()
    };
    let object = resource(device, &desc)?;
    let data = com::map(object.as_ptr(), 0)
        .ok_or(SoftwareGpuError::Failed("Map"))?
        .cast::<u8>();
    // SAFETY: the buffer holds `room` bytes, no fewer than `bytes` has, and the shader is not running.
    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), data.as_ptr(), bytes.len().min(room)) };
    let address = com::gpu_address(object.as_ptr());
    Ok(Buffer {
        object,
        data,
        length,
        address,
    })
}

/// The software card translates a shader for the processor as its first list
/// runs. With two at once, of two devices even, it reads through a null
/// pointer in `JITBaseVariable::OptimizeCopy` every other time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Runs closed lists in one call on a queue of their own kind and waits for
/// their end. Whoever comes meanwhile waits for its turn.
pub fn execute(
    device: &Owned,
    queue: &Owned,
    lists: &[*mut c_void],
) -> Result<(), SoftwareGpuError> {
    let _turn = ONE_AT_A_TIME.lock();
    let fence =
        com::create_fence(device.as_ptr()).ok_or(SoftwareGpuError::Failed("CreateFence"))?;
    let Ok(count) = u32::try_from(lists.len()) else {
        return Err(SoftwareGpuError::Failed("counting the lists"));
    };
    // SAFETY: the queue is a live ID3D12CommandQueue.
    let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue.as_ptr()) };
    // SAFETY: closed lists of the queue's own device and kind, in an array that outlives the call.
    unsafe { (table.execute_command_lists)(queue.as_ptr(), count, lists.as_ptr()) };
    if !com::signal(queue.as_ptr(), fence.as_ptr(), 1) {
        return Err(SoftwareGpuError::Failed("Signal"));
    }
    let deadline = Instant::now() + LONGEST_RUN;
    while com::completed(fence.as_ptr()) < 1 {
        if Instant::now() > deadline {
            return Err(SoftwareGpuError::TookTooLong);
        }
        std::thread::yield_now();
    }
    Ok(())
}

const ONE_SAMPLE: DxgiSampleDesc = DxgiSampleDesc {
    count: 1,
    quality: 0,
};

/// A buffer the processor sees for as long as it lives.
pub struct Buffer {
    pub object: Owned,
    pub data: NonNull<u8>,
    pub length: usize,
    pub address: u64,
}

impl Buffer {
    pub fn bytes(&self) -> Vec<u8> {
        // SAFETY: the mapping holds at least `length` bytes for as long as the buffer lives, and the shader has finished.
        unsafe { std::slice::from_raw_parts(self.data.as_ptr(), self.length) }.to_vec()
    }
}

/// A resource in memory the processor and the software card share, so
/// nothing is copied and no state is changed by hand.
pub fn resource(device: &Owned, desc: &D3d12ResourceDesc) -> Result<Owned, SoftwareGpuError> {
    let heap = D3d12HeapProperties {
        kind: D3D12_HEAP_TYPE_CUSTOM,
        cpu_page_property: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
        memory_pool_preference: D3D12_MEMORY_POOL_L0,
        ..D3d12HeapProperties::default()
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device.as_ptr()) };
    // SAFETY: the heap properties, the description, the id and the out pointer outlive the call, and no clear value is given.
    let result = unsafe {
        (table.create_committed_resource)(
            device.as_ptr(),
            &raw const heap,
            0,
            desc,
            D3D12_RESOURCE_STATE_COMMON,
            ptr::null(),
            &IID_ID3D12_RESOURCE,
            &raw mut out,
        )
    };
    made("CreateCommittedResource", result, out)
}

/// Writes a whole level of a texture `resource` made, whose texels take four
/// bytes each, row by row.
pub fn write_level(
    texture: &Owned,
    level: u32,
    (width, height): (u32, u32),
    texels: &[u8],
) -> Result<(), SoftwareGpuError> {
    if texels.len() as u64 != u64::from(width) * u64::from(height) * 4 {
        return Err(SoftwareGpuError::Failed("measuring the texture's level"));
    }
    // SAFETY: the resource is a live ID3D12Resource.
    let table = unsafe { vtbl::<ID3d12ResourceVtbl>(texture.as_ptr()) };
    // SAFETY: the resource lies in memory the CPU may write, and a null place asks for no pointer.
    let result = unsafe { (table.map)(texture.as_ptr(), level, ptr::null(), ptr::null_mut()) };
    answered("Map", result)?;
    // SAFETY: the level is mapped, and the texels hold a whole level of rows this wide.
    let result = unsafe {
        (table.write_to_subresource)(
            texture.as_ptr(),
            level,
            ptr::null(),
            texels.as_ptr().cast(),
            width * 4,
            width * height * 4,
        )
    };
    answered("WriteToSubresource", result)
}

/// The same with every call checked by Direct3D itself, which is how each
/// shader is run. One program has either these or the plain ones. The checks
/// take away each device made before them, all of a program's share one list of
/// errors, and a list that is told to read from an address that is made up, as
/// the tests of the hooks have them, ends the program. So the tests that run
/// shaders have a program of their own.
pub fn checked_device() -> Result<Owned, SoftwareGpuError> {
    static CHECKED: Once = Once::new();
    CHECKED.call_once(check_calls);
    device()
}

/// The software graphics card's Direct3D device.
pub fn device() -> Result<Owned, SoftwareGpuError> {
    let adapters = dxgi::adapters()?;
    let card = adapters
        .iter()
        .find(|adapter| adapter.is_software())
        .ok_or(SoftwareGpuError::NoCard)?;
    device_on(card)
}

/// The Direct3D device of any one card.
pub fn device_on(card: &Adapter) -> Result<Owned, SoftwareGpuError> {
    let entry =
        d3d12_entry(c"D3D12CreateDevice").ok_or(SoftwareGpuError::Missing("D3D12CreateDevice"))?;
    // SAFETY: D3D12CreateDevice has the signature d3d12.h gives it.
    let create = unsafe { std::mem::transmute::<RawEntry, CreateDevice>(entry) };
    let mut out = ptr::null_mut();
    // SAFETY: the adapter is live, and the id and the out pointer outlive the call.
    let result = unsafe {
        create(
            card.as_ptr(),
            D3D_FEATURE_LEVEL_11_0,
            &IID_ID3D12_DEVICE,
            &raw mut out,
        )
    };
    made("D3D12CreateDevice", result, out)
}

/// Has Direct3D check every call of the devices made from here on, where
/// Windows has its optional part for that.
fn check_calls() {
    let Some(entry) = d3d12_entry(c"D3D12GetDebugInterface") else {
        return;
    };
    // SAFETY: D3D12GetDebugInterface has the signature d3d12sdklayers.h gives it.
    let get = unsafe { std::mem::transmute::<RawEntry, GetDebugInterface>(entry) };
    let mut out = ptr::null_mut();
    // SAFETY: the id and the out pointer outlive the call.
    let result = unsafe { get(&IID_ID3D12_DEBUG, &raw mut out) };
    if result < 0 {
        return;
    }
    if let Some(debug) = Owned::from_out(out) {
        // SAFETY: the object is a live ID3D12Debug.
        let table = unsafe { vtbl::<ID3d12DebugVtbl>(debug.as_ptr()) };
        // SAFETY: the call takes nothing but the object.
        unsafe { (table.enable_debug_layer)(debug.as_ptr()) };
    }
}

type RawEntry = unsafe extern "system" fn() -> isize;

fn d3d12_entry(name: &std::ffi::CStr) -> Option<RawEntry> {
    let library: Vec<u16> = "d3d12.dll".encode_utf16().chain(Some(0)).collect();
    // SAFETY: the name is a NUL terminated wide string that outlives the call.
    let module = unsafe {
        LoadLibraryExW(
            library.as_ptr(),
            ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
    };
    if module.is_null() {
        return None;
    }
    // SAFETY: the module is loaded and never unloaded, and the name is NUL terminated.
    unsafe { GetProcAddress(module, name.as_ptr().cast()) }
}

/// The constants, the texture's table, the buffers and the outputs, in that
/// order.
pub fn root_signature(device: &Owned, layout: Layout) -> Result<Owned, SoftwareGpuError> {
    let range = D3d12DescriptorRange {
        kind: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
        count: 1,
        base_register: layout.texture,
        register_space: 0,
        offset_in_table: 0,
    };
    let view = |kind: i32, register: u32| D3d12RootParameter {
        kind,
        binding: D3d12RootParameterBinding {
            descriptor: D3d12RootDescriptor {
                register,
                register_space: 0,
            },
        },
        visibility: 0,
    };
    let mut parameters = vec![
        view(D3D12_ROOT_PARAMETER_TYPE_CBV, layout.constants),
        D3d12RootParameter {
            kind: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            binding: D3d12RootParameterBinding {
                table: D3d12RootDescriptorTable {
                    count: 1,
                    ranges: &raw const range,
                },
            },
            visibility: 0,
        },
    ];
    let buffers = layout.buffers.iter();
    parameters.extend(buffers.map(|&register| view(D3D12_ROOT_PARAMETER_TYPE_SRV, register)));
    let outputs = layout.outputs.iter();
    parameters.extend(outputs.map(|&register| view(D3D12_ROOT_PARAMETER_TYPE_UAV, register)));
    signature_of(device, &parameters)
}

/// A root signature of these parameters.
fn signature_of(
    device: &Owned,
    parameters: &[D3d12RootParameter],
) -> Result<Owned, SoftwareGpuError> {
    let Ok(parameter_count) = u32::try_from(parameters.len()) else {
        return Err(SoftwareGpuError::Failed("counting the shader's registers"));
    };
    let desc = D3d12RootSignatureDesc {
        parameter_count,
        parameters: parameters.as_ptr(),
        static_sampler_count: 0,
        static_samplers: ptr::null(),
        flags: 0,
    };

    let entry = d3d12_entry(c"D3D12SerializeRootSignature")
        .ok_or(SoftwareGpuError::Missing("D3D12SerializeRootSignature"))?;
    // SAFETY: D3D12SerializeRootSignature has the signature d3d12.h gives it.
    let serialize = unsafe { std::mem::transmute::<RawEntry, SerializeRootSignature>(entry) };
    let mut out = ptr::null_mut();
    // SAFETY: the description, the parameters and the range it names and the out pointer outlive the call, and no text of the errors is asked for.
    let result = unsafe {
        serialize(
            &raw const desc,
            D3D_ROOT_SIGNATURE_VERSION_1,
            &raw mut out,
            ptr::null_mut(),
        )
    };
    let blob = made("D3D12SerializeRootSignature", result, out)?;
    // SAFETY: the blob is a live ID3DBlob.
    let table = unsafe { vtbl::<ID3dBlobVtbl>(blob.as_ptr()) };
    // SAFETY: the call only reads where the blob's bytes lie.
    let bytes = unsafe { (table.get_buffer_pointer)(blob.as_ptr()) };
    // SAFETY: the call only reads the blob's length.
    let length = unsafe { (table.get_buffer_size)(blob.as_ptr()) };

    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device.as_ptr()) };
    // SAFETY: the blob's bytes, the id and the out pointer outlive the call.
    let result = unsafe {
        (table.create_root_signature)(
            device.as_ptr(),
            0,
            bytes,
            length,
            &IID_ID3D12_ROOT_SIGNATURE,
            &raw mut out,
        )
    };
    made("CreateRootSignature", result, out)
}

fn answered(call: &'static str, result: HRESULT) -> Result<(), SoftwareGpuError> {
    if result < 0 {
        Err(SoftwareGpuError::Call { call, result })
    } else {
        Ok(())
    }
}

/// The object a creating call wrote into `out`.
pub fn made(
    call: &'static str,
    result: HRESULT,
    out: *mut c_void,
) -> Result<Owned, SoftwareGpuError> {
    answered(call, result)?;
    Owned::from_out(out).ok_or(SoftwareGpuError::Failed(call))
}
