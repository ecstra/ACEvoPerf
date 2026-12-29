//! A depth with several samples a pixel, filled for a test. Direct3D copies
//! nothing into such a texture, so its numbers are drawn into it.

use std::ffi::c_void;
use std::ptr;

use super::{Buffer, SoftwareGpuError, buffer, made};
use crate::com::{self, Heap, Owned, vtbl};
use crate::sys::d3d12::drawing::{
    D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D12_COMPARISON_FUNC_ALWAYS, D3D12_CULL_MODE_NONE,
    D3D12_DEPTH_WRITE_MASK_ALL, D3D12_DESCRIPTOR_HEAP_FLAG_NONE, D3D12_DESCRIPTOR_HEAP_TYPE_DSV,
    D3D12_DSV_DIMENSION_TEXTURE2DMS, D3D12_FILL_MODE_SOLID, D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
    D3d12BlendDesc, D3d12DepthStencilDesc, D3d12DepthViewDesc, D3d12GraphicsPipelineStateDesc,
    D3d12InputLayoutDesc, D3d12RasterizerDesc, D3d12StreamOutputDesc,
};
use crate::sys::d3d12::{
    D3d12ShaderBytecode, DXGI_FORMAT_D32_FLOAT, DxgiSampleDesc, ID3d12DeviceVtbl,
    ID3d12GraphicsCommandListVtbl, IID_ID3D12_PIPELINE_STATE,
};

/// The two programs, the corners of one triangle over the whole picture and
/// the depth of each sample. The first one holds their root signature.
pub const CORNERS: &[u8] = include_bytes!("samples_corners.dxil");
pub const DEPTH: &[u8] = include_bytes!("samples_depth.dxil");

/// What fills one depth, which has to live until its list has run.
pub struct Filling {
    size: [u32; 2],
    samples: u32,
    signature: Owned,
    pipeline: Owned,
    view: Heap,
    texels: Buffer,
}

impl Filling {
    /// `texels` has all samples of a pixel one after the other, row by row.
    pub fn new(
        device: &Owned,
        depth: &Owned,
        (size, samples): ([u32; 2], u32),
        texels: &[f32],
    ) -> Result<Filling, SoftwareGpuError> {
        let failed = SoftwareGpuError::Failed;
        let at = device.as_ptr();
        let kind = (
            D3D12_DESCRIPTOR_HEAP_TYPE_DSV,
            D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
        );
        let view = com::create_heap(at, kind, 1).ok_or(failed("CreateDescriptorHeap"))?;
        let desc = D3d12DepthViewDesc {
            format: DXGI_FORMAT_D32_FLOAT,
            dimension: D3D12_DSV_DIMENSION_TEXTURE2DMS,
            ..D3d12DepthViewDesc::default()
        };
        // SAFETY: the device is a live ID3D12Device.
        let table = unsafe { vtbl::<ID3d12DeviceVtbl>(at) };
        // SAFETY: the texture is a live depth, the description outlives the call, and the place is the heap's own.
        unsafe {
            (table.create_depth_stencil_view)(at, depth.as_ptr(), &raw const desc, view.cpu_start);
        }
        let signature =
            com::create_root_signature(at, CORNERS).ok_or(failed("CreateRootSignature"))?;
        let bytes: Vec<u8> = texels
            .iter()
            .flat_map(|texel| texel.to_le_bytes())
            .collect();
        Ok(Filling {
            size,
            samples,
            pipeline: pipeline(at, &signature, samples)?,
            signature,
            view,
            texels: buffer(device, &bytes, bytes.len())?,
        })
    }

    /// Draws all of it, the depth being in the state for that.
    ///
    /// # Safety
    ///
    /// `list` is a live graphics list that is recording, `table` its own.
    pub unsafe fn record(&self, list: *mut c_void, table: &ID3d12GraphicsCommandListVtbl) {
        let [wide, high] = self.size;
        // SAFETY: the root signature lives until the list has run.
        unsafe { (table.set_graphics_root_signature)(list, self.signature.as_ptr()) };
        // SAFETY: as above, for the pipeline that was made with it.
        unsafe { (table.set_pipeline_state)(list, self.pipeline.as_ptr()) };
        // SAFETY: a list of triangles, as the pipeline takes them.
        unsafe { (table.ia_set_primitive_topology)(list, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST) };
        for (place, value) in (0..).zip([wide, self.samples]) {
            // SAFETY: the parameter has room for these two constants.
            unsafe { (table.set_graphics_root_32bit_constant)(list, 0, value, place) };
        }
        // SAFETY: the parameter is an input's, and the buffer lives until the list has run.
        unsafe { (table.set_graphics_root_shader_resource_view)(list, 1, self.texels.address) };
        let side = |pixels: u32| f32::from(u16::try_from(pixels).unwrap_or(u16::MAX));
        let viewport = [0.0, 0.0, side(wide), side(high), 0.0, 1.0];
        // SAFETY: one viewport that outlives the call.
        unsafe { (table.rs_set_viewports)(list, 1, &raw const viewport) };
        let area = [0, 0, wide, high].map(u32::cast_signed);
        // SAFETY: as above, one area.
        unsafe { (table.rs_set_scissor_rects)(list, 1, &raw const area) };
        let view = &raw const self.view.cpu_start;
        // SAFETY: no colours, and one live view of a depth in an array that outlives the call.
        unsafe { (table.om_set_render_targets)(list, 0, ptr::null(), 0, view) };
        // SAFETY: the shader makes the three corners from their numbers alone.
        unsafe { (table.draw_instanced)(list, 3, 1, 0, 0) };
    }
}

/// Writes a depth for each sample, whatever stands there.
fn pipeline(
    device: *mut c_void,
    signature: &Owned,
    samples: u32,
) -> Result<Owned, SoftwareGpuError> {
    let shader = |bytes: &'static [u8]| D3d12ShaderBytecode {
        bytes: bytes.as_ptr().cast(),
        length: bytes.len(),
    };
    let none = D3d12ShaderBytecode {
        bytes: ptr::null(),
        length: 0,
    };
    let desc = D3d12GraphicsPipelineStateDesc {
        root_signature: signature.as_ptr(),
        vertex_shader: shader(CORNERS),
        pixel_shader: shader(DEPTH),
        domain_shader: none,
        hull_shader: none,
        geometry_shader: none,
        stream_output: D3d12StreamOutputDesc {
            declaration: ptr::null(),
            entries: 0,
            strides: ptr::null(),
            stride_count: 0,
            rasterized: 0,
        },
        blend: D3d12BlendDesc::default(),
        sample_mask: u32::MAX,
        rasterizer: D3d12RasterizerDesc {
            fill: D3D12_FILL_MODE_SOLID,
            cull: D3D12_CULL_MODE_NONE,
            ..D3d12RasterizerDesc::default()
        },
        depth_stencil: D3d12DepthStencilDesc {
            depth: 1,
            depth_writes: D3D12_DEPTH_WRITE_MASK_ALL,
            depth_compare: D3D12_COMPARISON_FUNC_ALWAYS,
            ..D3d12DepthStencilDesc::default()
        },
        input_layout: D3d12InputLayoutDesc {
            elements: ptr::null(),
            count: 0,
        },
        strip_cut: 0,
        topology: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
        target_count: 0,
        target_formats: [0; 8],
        depth_format: DXGI_FORMAT_D32_FLOAT,
        sample_desc: DxgiSampleDesc {
            count: samples,
            quality: 0,
        },
        node_mask: 0,
        cached: none,
        flags: 0,
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the description, all it names, the id and the out pointer outlive the call.
    let result = unsafe {
        (table.create_graphics_pipeline_state)(
            device,
            &raw const desc,
            &IID_ID3D12_PIPELINE_STATE,
            &raw mut out,
        )
    };
    made("CreateGraphicsPipelineState", result, out)
}
