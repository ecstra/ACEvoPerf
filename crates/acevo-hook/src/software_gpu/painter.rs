//! Runs a compute shader that reads pictures and writes one, as the steps of a
//! frame do.

use std::ffi::c_void;
use std::ptr;
use std::sync::Mutex;

use acevo_sys::d3d12::{
    D3D12_COMMAND_LIST_TYPE_COMPUTE, D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
    D3D12_DESCRIPTOR_RANGE_TYPE_UAV, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
    D3D12_ROOT_PARAMETER_TYPE_CBV, D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
    D3d12DescriptorRange, D3d12ResourceDesc, D3d12RootDescriptor, D3d12RootDescriptorTable,
    D3d12RootParameter, D3d12RootParameterBinding, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32G32_FLOAT,
    ID3d12DeviceVtbl, ID3d12GraphicsCommandListVtbl, ID3d12ResourceVtbl,
};

use super::{
    ONE_SAMPLE, SoftwareGpuError, answered, buffer, compute_pipeline, device, execute, resource,
    signature_of,
};
use crate::gpu_timer::com::{self, Heap, Owned, vtbl};

/// The software card translates a shader for the processor as its first list
/// runs. With two at once, of two devices even, it reads through a null
/// pointer in `JITBaseVariable::OptimizeCopy` every other time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A picture of one or two floats a texel, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// How many floats a texel has.
    pub floats: u32,
    pub texels: Vec<f32>,
}

impl Picture {
    /// One whose texels are all nought.
    pub fn empty(width: u32, height: u32, floats: u32) -> Picture {
        let count = width as usize * height as usize * floats as usize;
        Picture {
            width,
            height,
            floats,
            texels: vec![0.0; count],
        }
    }

    fn format(&self) -> Result<u32, SoftwareGpuError> {
        match self.floats {
            1 => Ok(DXGI_FORMAT_R32_FLOAT),
            2 => Ok(DXGI_FORMAT_R32G32_FLOAT),
            _ => Err(SoftwareGpuError::Failed("choosing the picture's format")),
        }
    }

    fn row_bytes(&self) -> u32 {
        self.width * self.floats * 4
    }
}

/// A shader ready to run, which reads its constants at `b0`, its pictures from
/// `t0` on and writes to `u0`.
pub struct Painter {
    device: Owned,
    queue: Owned,
    signature: Owned,
    pipeline: Owned,
    inputs: u32,
}

impl Painter {
    /// Makes a pipeline of the compiled `shader`, which reads this many
    /// pictures. Direct3D refuses one that reads anything else.
    pub fn new(shader: &[u8], inputs: u32) -> Result<Painter, SoftwareGpuError> {
        let device = device()?;
        let queue = com::create_queue(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_COMPUTE)
            .ok_or(SoftwareGpuError::Failed("CreateCommandQueue"))?;
        let signature = root_signature(&device, inputs)?;
        let pipeline = compute_pipeline(&device, &signature, shader)?;
        Ok(Painter {
            device,
            queue,
            signature,
            pipeline,
            inputs,
        })
    }

    /// Runs this many groups across and down over `picture`, which keeps what
    /// the shader leaves alone.
    pub fn run(
        &self,
        groups: [u32; 2],
        constants: &[u8],
        inputs: &[&Picture],
        picture: &mut Picture,
    ) -> Result<(), SoftwareGpuError> {
        if inputs.len() != self.inputs as usize {
            return Err(SoftwareGpuError::Failed("counting the pictures"));
        }
        let constants = buffer(&self.device, constants, constants.len())?;
        let mut textures = Vec::with_capacity(inputs.len() + 1);
        for input in inputs {
            textures.push(self.texture(input, 0)?);
        }
        let output = self.texture(picture, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)?;
        let heap = self.heap(&textures, &output)?;

        let kind = D3D12_COMMAND_LIST_TYPE_COMPUTE;
        let allocator = com::create_allocator(self.device.as_ptr(), kind)
            .ok_or(SoftwareGpuError::Failed("CreateCommandAllocator"))?;
        let list = com::create_list(self.device.as_ptr(), kind, allocator.as_ptr())
            .ok_or(SoftwareGpuError::Failed("CreateCommandList"))?;
        if !com::reopen(list.as_ptr(), allocator.as_ptr()) {
            return Err(SoftwareGpuError::Failed("Reset"));
        }
        self.record(list.as_ptr(), groups, constants.address, &heap);
        if !com::close(list.as_ptr()) {
            return Err(SoftwareGpuError::Failed("Close"));
        }
        let turn = ONE_AT_A_TIME.lock();
        execute(&self.device, &self.queue, &[list.as_ptr()])?;
        drop(turn);
        read(&output, picture)
    }

    fn record(&self, list: *mut c_void, [across, down]: [u32; 2], constants: u64, heap: &Heap) {
        // SAFETY: the list is a live ID3D12GraphicsCommandList.
        let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
        // SAFETY: a live pipeline of the list's own kind.
        unsafe { (table.set_pipeline_state)(list, self.pipeline.as_ptr()) };
        // SAFETY: the signature is the one the pipeline was made with.
        unsafe { (table.set_compute_root_signature)(list, self.signature.as_ptr()) };
        let heaps = heap.object.as_ptr();
        // SAFETY: one live heap a shader may see, whose array of one outlives the call.
        unsafe { (table.set_descriptor_heaps)(list, 1, &raw const heaps) };
        // SAFETY: parameter 0 of the signature is the constants.
        unsafe { (table.set_compute_root_constant_buffer_view)(list, 0, constants) };
        // SAFETY: parameter 1 of the signature is the table of all pictures.
        unsafe { (table.set_compute_root_descriptor_table)(list, 1, heap.gpu_start) };
        // SAFETY: everything the shader reads and writes is bound and lives until the fence is reached.
        unsafe { (table.dispatch)(list, across, down, 1) };
    }

    /// A texture with what the picture holds.
    fn texture(&self, picture: &Picture, flags: u32) -> Result<Owned, SoftwareGpuError> {
        let bytes: Vec<u8> = picture
            .texels
            .iter()
            .flat_map(|texel| texel.to_le_bytes())
            .collect();
        let row = picture.row_bytes();
        let all = row * picture.height;
        if bytes.len() != all as usize {
            return Err(SoftwareGpuError::Failed("measuring the picture"));
        }
        let desc = D3d12ResourceDesc {
            dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            width: u64::from(picture.width),
            height: picture.height,
            depth_or_array_size: 1,
            mip_levels: 1,
            format: picture.format()?,
            sample_desc: ONE_SAMPLE,
            // so no state has to be changed by hand
            flags: flags | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
            ..D3d12ResourceDesc::default()
        };
        let texture = resource(&self.device, &desc)?;
        let raw = texture.as_ptr();
        // SAFETY: the resource is a live ID3D12Resource.
        let table = unsafe { vtbl::<ID3d12ResourceVtbl>(raw) };
        // SAFETY: the resource lies in memory the CPU may write, and a null place asks for no pointer.
        let result = unsafe { (table.map)(raw, 0, ptr::null(), ptr::null_mut()) };
        answered("Map", result)?;
        // SAFETY: the level is mapped, and the bytes hold all its rows, as measured above.
        let result = unsafe {
            (table.write_to_subresource)(raw, 0, ptr::null(), bytes.as_ptr().cast(), row, all)
        };
        answered("WriteToSubresource", result)?;
        Ok(texture)
    }

    /// A heap a shader may see, with all pictures it reads and then the one it
    /// writes.
    fn heap(&self, inputs: &[Owned], output: &Owned) -> Result<Heap, SoftwareGpuError> {
        let device = self.device.as_ptr();
        let heap = com::create_shader_heap(device, self.inputs + 1)
            .ok_or(SoftwareGpuError::Failed("CreateDescriptorHeap"))?;
        // SAFETY: the device is a live ID3D12Device.
        let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
        let mut place = heap.cpu_start;
        for input in inputs {
            // SAFETY: the place is the heap's own, and no description asks for the whole texture in its own format.
            unsafe {
                (table.create_shader_resource_view)(device, input.as_ptr(), ptr::null(), place);
            }
            place += heap.step as usize;
        }
        // SAFETY: as above, for the last place, and the texture allows unordered access.
        unsafe {
            (table.create_unordered_access_view)(
                device,
                output.as_ptr(),
                ptr::null_mut(),
                ptr::null(),
                place,
            );
        }
        Ok(heap)
    }
}

/// Reads what the shader left in the texture back into the picture.
fn read(texture: &Owned, picture: &mut Picture) -> Result<(), SoftwareGpuError> {
    let raw = texture.as_ptr();
    let row = picture.row_bytes();
    // SAFETY: the resource is a live ID3D12Resource.
    let table = unsafe { vtbl::<ID3d12ResourceVtbl>(raw) };
    // SAFETY: the texture is mapped since it was filled, and the texels take all its rows.
    let result = unsafe {
        (table.read_from_subresource)(
            raw,
            picture.texels.as_mut_ptr().cast(),
            row,
            row * picture.height,
            0,
            ptr::null(),
        )
    };
    answered("ReadFromSubresource", result)
}

/// The constants and one table with the pictures a shader reads and the one it
/// writes behind them.
fn root_signature(device: &Owned, inputs: u32) -> Result<Owned, SoftwareGpuError> {
    let range = |kind, count, offset_in_table| D3d12DescriptorRange {
        kind,
        count,
        base_register: 0,
        register_space: 0,
        offset_in_table,
    };
    let written = range(D3D12_DESCRIPTOR_RANGE_TYPE_UAV, 1, inputs);
    // Direct3D takes no range of nothing
    let ranges = if inputs == 0 {
        vec![written]
    } else {
        vec![range(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, inputs, 0), written]
    };
    let Ok(count) = u32::try_from(ranges.len()) else {
        return Err(SoftwareGpuError::Failed("counting the ranges"));
    };
    let parameters = [
        D3d12RootParameter {
            kind: D3D12_ROOT_PARAMETER_TYPE_CBV,
            binding: D3d12RootParameterBinding {
                descriptor: D3d12RootDescriptor {
                    register: 0,
                    register_space: 0,
                },
            },
            visibility: 0,
        },
        D3d12RootParameter {
            kind: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            binding: D3d12RootParameterBinding {
                table: D3d12RootDescriptorTable {
                    count,
                    ranges: ranges.as_ptr(),
                },
            },
            visibility: 0,
        },
    ];
    signature_of(device, &parameters)
}
