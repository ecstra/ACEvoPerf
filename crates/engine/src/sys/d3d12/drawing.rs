//! What Direct3D 12 needs for a texture with several samples a pixel and for
//! a draw into a depth of that kind.

use std::ffi::c_void;

use super::{D3d12ShaderBytecode, DxgiSampleDesc};

pub const D3D12_DESCRIPTOR_HEAP_TYPE_DSV: i32 = 3;
pub const D3D12_DESCRIPTOR_HEAP_FLAG_NONE: i32 = 0;
pub const D3D12_DSV_DIMENSION_TEXTURE2D: i32 = 3;
pub const D3D12_DSV_DIMENSION_TEXTURE2DMS: i32 = 5;
pub const D3D12_SRV_DIMENSION_TEXTURE2D: i32 = 4;
pub const D3D12_SRV_DIMENSION_TEXTURE2DMS: i32 = 6;
pub const D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE: u32 = 8;
pub const D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST: i32 = 4;
pub const D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE: i32 = 3;
pub const D3D12_FILL_MODE_SOLID: i32 = 3;
pub const D3D12_CULL_MODE_NONE: i32 = 1;
pub const D3D12_DEPTH_WRITE_MASK_ALL: i32 = 1;
pub const D3D12_COMPARISON_FUNC_ALWAYS: i32 = 8;

/// `D3D12_DEPTH_STENCIL_VIEW_DESC` of a texture's finest level.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12DepthViewDesc {
    pub format: u32,
    pub dimension: i32,
    pub flags: i32,
    pub level: [u32; 3],
}

/// `D3D12_SHADER_RESOURCE_VIEW_DESC` of a texture's levels. The first number
/// of the union starts on eight bytes, so four lie idle before it. One with
/// several samples a pixel has a single level and names none.
#[repr(C, align(8))]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12TextureViewDesc {
    pub format: u32,
    pub dimension: i32,
    pub mapping: u32,
    pub idle: u32,
    pub finest_level: u32,
    pub levels: u32,
    pub plane: u32,
    pub least_level: f32,
    pub rest_of_the_union: [u32; 2],
}

/// `D3D12_STREAM_OUTPUT_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12StreamOutputDesc {
    pub declaration: *const c_void,
    pub entries: u32,
    pub strides: *const u32,
    pub stride_count: u32,
    pub rasterized: u32,
}

/// `D3D12_RENDER_TARGET_BLEND_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12TargetBlendDesc {
    pub blends: i32,
    pub logic: i32,
    pub factors_and_operations: [i32; 7],
    pub write_mask: u8,
}

/// `D3D12_BLEND_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12BlendDesc {
    pub alpha_to_coverage: i32,
    pub independent: i32,
    pub targets: [D3d12TargetBlendDesc; 8],
}

/// `D3D12_RASTERIZER_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12RasterizerDesc {
    pub fill: i32,
    pub cull: i32,
    pub front_counter_clockwise: i32,
    pub depth_bias: i32,
    pub depth_bias_most: f32,
    pub depth_bias_by_slope: f32,
    pub depth_clip: i32,
    pub multisample: i32,
    pub smooth_lines: i32,
    pub forced_samples: u32,
    pub conservative: i32,
}

/// `D3D12_DEPTH_STENCILOP_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12StencilFaceDesc {
    pub operations: [i32; 3],
    pub compare: i32,
}

/// `D3D12_DEPTH_STENCIL_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct D3d12DepthStencilDesc {
    pub depth: i32,
    pub depth_writes: i32,
    pub depth_compare: i32,
    pub stencil: i32,
    pub stencil_read: u8,
    pub stencil_write: u8,
    pub front: D3d12StencilFaceDesc,
    pub back: D3d12StencilFaceDesc,
}

/// `D3D12_INPUT_LAYOUT_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12InputLayoutDesc {
    pub elements: *const c_void,
    pub count: u32,
}

/// `D3D12_GRAPHICS_PIPELINE_STATE_DESC`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct D3d12GraphicsPipelineStateDesc {
    pub root_signature: *mut c_void,
    pub vertex_shader: D3d12ShaderBytecode,
    pub pixel_shader: D3d12ShaderBytecode,
    pub domain_shader: D3d12ShaderBytecode,
    pub hull_shader: D3d12ShaderBytecode,
    pub geometry_shader: D3d12ShaderBytecode,
    pub stream_output: D3d12StreamOutputDesc,
    pub blend: D3d12BlendDesc,
    pub sample_mask: u32,
    pub rasterizer: D3d12RasterizerDesc,
    pub depth_stencil: D3d12DepthStencilDesc,
    pub input_layout: D3d12InputLayoutDesc,
    pub strip_cut: i32,
    pub topology: i32,
    pub target_count: u32,
    pub target_formats: [u32; 8],
    pub depth_format: u32,
    pub sample_desc: DxgiSampleDesc,
    pub node_mask: u32,
    pub cached: D3d12ShaderBytecode,
    pub flags: i32,
}

const _: () = assert!(size_of::<D3d12DepthViewDesc>() == 24);
const _: () = assert!(size_of::<D3d12TextureViewDesc>() == 40);
const _: () = assert!(size_of::<D3d12StreamOutputDesc>() == 32);
const _: () = assert!(size_of::<D3d12BlendDesc>() == 328);
const _: () = assert!(size_of::<D3d12RasterizerDesc>() == 44);
const _: () = assert!(size_of::<D3d12DepthStencilDesc>() == 52);
const _: () = assert!(size_of::<D3d12GraphicsPipelineStateDesc>() == 656);
