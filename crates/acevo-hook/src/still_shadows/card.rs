//! The mod's own pictures of the sun's shadows on the graphics card, one
//! beside each of the game's, and the calls that fill them and put them into
//! the game's.

use std::ffi::c_void;
use std::ptr;

use acevo_sys::d3d12::drawing::{
    D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D12_CLEAR_FLAG_DEPTH, D3D12_COMPARISON_FUNC_GREATER,
    D3D12_CULL_MODE_NONE, D3D12_DEPTH_WRITE_MASK_ALL, D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
    D3D12_DESCRIPTOR_HEAP_TYPE_DSV, D3D12_DSV_DIMENSION_TEXTURE2DARRAY, D3D12_FILL_MODE_SOLID,
    D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
    D3D12_SRV_DIMENSION_TEXTURE2DARRAY, D3d12BlendDesc, D3d12DepthClearValue,
    D3d12DepthStencilDesc, D3d12DepthViewDesc, D3d12GraphicsPipelineStateDesc,
    D3d12InputLayoutDesc, D3d12RasterizerDesc, D3d12SlicesViewDesc, D3d12StreamOutputDesc,
    DXGI_FORMAT_D16_UNORM, DXGI_FORMAT_R16_TYPELESS, DXGI_FORMAT_R16_UNORM,
};
use acevo_sys::d3d12::{
    D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING, D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
    D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, D3D12_HEAP_TYPE_DEFAULT,
    D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL,
    D3D12_RESOURCE_STATE_DEPTH_WRITE, D3D12_TEXTURE_LAYOUT_UNKNOWN, D3d12DescriptorHeapDesc,
    D3d12HeapProperties, D3d12ResourceDesc, D3d12ShaderBytecode, D3d12TransitionBarrier,
    DxgiSampleDesc, ID3d12DescriptorHeapVtbl, ID3d12DeviceVtbl, ID3d12GraphicsCommandListVtbl,
    IID_ID3D12_DESCRIPTOR_HEAP, IID_ID3D12_PIPELINE_STATE, IID_ID3D12_RESOURCE,
};

use super::part::Step;
use crate::gpu_timer::com::{self, Owned, vtbl};

/// Where the root signature in `together.hlsl` has the table with the
/// picture.
const PICTURE: u32 = 0;

/// The states a picture of the mod's goes through.
const READ: i32 = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
const WRITTEN: i32 = D3D12_RESOURCE_STATE_DEPTH_WRITE;

/// The bytes of a texel.
const TEXEL: u64 = 2;

/// The compiled shaders that put a kept picture into the game's. The first
/// carries the root signature of both.
#[derive(Clone, Copy, Debug)]
pub struct Shaders {
    /// Three corners that cover the picture.
    pub corners: &'static [u8],
    /// The depth of the kept picture at each texel.
    pub depth: &'static [u8],
}

/// Which of the mod's parts Direct3D did not make.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("Direct3D could not make {0}")]
pub struct CardError(&'static str);

/// How many pictures there are, and how many texels a side they have at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Room {
    pub(crate) pictures: u32,
    pub(crate) size: u32,
}

/// The mod's own pictures and what puts them into the game's.
pub(crate) struct Card {
    room: Room,
    own: Owned,
    /// The heap of the views a picture is written through, where the first
    /// one lies and how far the next.
    _writes: Owned,
    first_view: usize,
    view_step: usize,
    /// The same of the views it is read through, as the card has them.
    reads: Owned,
    first_table: u64,
    table_step: u64,
    signature: Owned,
    pipeline: Owned,
}

// SAFETY: Direct3D 12's objects are free threaded, and nothing here changes once it is made.
unsafe impl Sync for Card {}

impl Card {
    pub(crate) fn on(device: &Owned, shaders: &Shaders, room: Room) -> Result<Card, CardError> {
        let raw = device.as_ptr();
        let own = pictures(raw, room).ok_or(CardError("the pictures"))?;
        com::set_name(own.as_ptr(), "acevo still shadows");
        let writes = heap(raw, D3D12_DESCRIPTOR_HEAP_TYPE_DSV, room.pictures)
            .ok_or(CardError("the heap a picture is written through"))?;
        let reads = heap(raw, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, room.pictures)
            .ok_or(CardError("the heap a picture is read through"))?;
        // SAFETY: the device is a live ID3D12Device.
        let table = unsafe { vtbl::<ID3d12DeviceVtbl>(raw) };
        let step = |kind| {
            // SAFETY: the call only looks a size up.
            unsafe { (table.get_descriptor_size)(raw, kind) }
        };
        let view_step = usize::try_from(step(D3D12_DESCRIPTOR_HEAP_TYPE_DSV)).unwrap_or_default();
        let first_view = processor_start(&writes);
        let table_step = step(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        let read_step = usize::try_from(table_step).unwrap_or_default();
        let first_read = processor_start(&reads);
        // each has views of its own, since the card may write one while it reads another
        for picture in 0..room.pictures {
            let written = D3d12DepthViewDesc {
                format: DXGI_FORMAT_D16_UNORM,
                dimension: D3D12_DSV_DIMENSION_TEXTURE2DARRAY,
                first_slice: picture,
                slices: 1,
                ..D3d12DepthViewDesc::default()
            };
            let place = place_of(first_view, view_step, picture);
            // SAFETY: a live texture with this slice, and a place in the heap made above with one for each.
            unsafe {
                (table.create_depth_stencil_view)(raw, own.as_ptr(), &raw const written, place);
            }
            let read = D3d12SlicesViewDesc {
                format: DXGI_FORMAT_R16_UNORM,
                dimension: D3D12_SRV_DIMENSION_TEXTURE2DARRAY,
                mapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                levels: 1,
                first_slice: picture,
                slices: 1,
                ..D3d12SlicesViewDesc::default()
            };
            let place = place_of(first_read, read_step, picture);
            // SAFETY: as above, and the description is the one of a view of slices.
            unsafe {
                (table.create_shader_resource_view)(
                    raw,
                    own.as_ptr(),
                    (&raw const read).cast(),
                    place,
                );
            }
        }
        let signature = com::create_root_signature(raw, shaders.corners)
            .ok_or(CardError("the root signature"))?;
        let pipeline = pipeline(raw, &signature, shaders).ok_or(CardError("the pipeline"))?;
        Ok(Card {
            room,
            own,
            _writes: writes,
            first_view,
            view_step,
            first_table: card_start(&reads),
            table_step: u64::from(table_step),
            reads,
            signature,
            pipeline,
        })
    }

    pub(crate) fn room(&self) -> Room {
        self.room
    }

    /// Its texture and the view a picture of it is written through, for a
    /// test that has one of these stand in for the game's.
    #[cfg(feature = "software-gpu")]
    pub(crate) fn seen(&self, picture: u32) -> (*mut c_void, usize) {
        let view = place_of(self.first_view, self.view_step, picture);
        (self.own.as_ptr(), view)
    }

    /// Has a picture that stands in for the game's be read again behind its
    /// pass.
    #[cfg(feature = "software-gpu")]
    pub(crate) fn rested(&self, list: *mut c_void, picture: u32) {
        self.change(list, picture, [WRITTEN, READ]);
    }

    /// The bytes its pictures take on the card.
    pub(crate) fn bytes(&self) -> u64 {
        let side = u64::from(self.room.size);
        side * side * TEXEL * u64::from(self.room.pictures)
    }

    /// Tells an open list one step of a pass that draws this picture, where
    /// the game draws into its own through the view at `game_s`. After the
    /// last step nothing of the game's may follow in the list, since its
    /// heaps, its root signature and its pipeline are the mod's by then.
    pub(crate) fn step(&self, list: *mut c_void, step: Step, picture: u32, game_s: usize) {
        if picture >= self.room.pictures {
            return;
        }
        let own = place_of(self.first_view, self.view_step, picture);
        match step {
            Step::Open => {
                self.change(list, picture, [READ, WRITTEN]);
                empty(list, own);
            }
            Step::IntoOwn => draw_into(list, own),
            Step::IntoGame => draw_into(list, game_s),
            Step::Close => {
                draw_into(list, game_s);
                self.change(list, picture, [WRITTEN, READ]);
                self.together(list, picture);
            }
            Step::Together => {
                draw_into(list, game_s);
                self.together(list, picture);
            }
        }
    }

    fn change(&self, list: *mut c_void, picture: u32, [before, after]: [i32; 2]) {
        let barrier = D3d12TransitionBarrier {
            kind: 0,
            flags: 0,
            resource: self.own.as_ptr(),
            // a texture with one level has a picture in each part
            subresource: picture,
            before,
            after,
        };
        // SAFETY: the list is a live ID3D12GraphicsCommandList open for recording.
        let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
        // SAFETY: one barrier that outlives the call, for a texture that outlives the list.
        unsafe { (table.resource_barrier)(list, 1, &raw const barrier) };
    }

    /// Draws the depth of the mod's picture into the one that is set, where
    /// it is nearer to the sun.
    fn together(&self, list: *mut c_void, picture: u32) {
        // SAFETY: the list is a live ID3D12GraphicsCommandList open for recording.
        let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
        let heap = self.reads.as_ptr();
        // SAFETY: one live heap a shader may see, in an array that outlives the call.
        unsafe { (table.set_descriptor_heaps)(list, 1, &raw const heap) };
        // SAFETY: the root signature outlives the list.
        unsafe { (table.set_graphics_root_signature)(list, self.signature.as_ptr()) };
        // SAFETY: the pipeline was made with that root signature and outlives the list.
        unsafe { (table.set_pipeline_state)(list, self.pipeline.as_ptr()) };
        let own = self.first_table + self.table_step * u64::from(picture);
        // SAFETY: the parameter is a table in that root signature, and it lies in the heap set above.
        unsafe { (table.set_graphics_root_descriptor_table)(list, PICTURE, own) };
        // SAFETY: a list of triangles, as the pipeline takes them.
        unsafe { (table.ia_set_primitive_topology)(list, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST) };
        // SAFETY: the shader makes the three corners from their numbers alone.
        unsafe { (table.draw_instanced)(list, 3, 1, 0, 0) };
    }
}

/// Has the list draw into the depth picture behind this view alone.
fn draw_into(list: *mut c_void, view: usize) {
    // SAFETY: the list is a live ID3D12GraphicsCommandList open for recording.
    let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
    // SAFETY: the view is the game's own of the pass or one of the mod's, and its number outlives the call.
    unsafe { (table.om_set_render_targets)(list, 0, ptr::null(), 0, &raw const view) };
}

/// Empties the depth picture behind a view, as far from the sun as it goes.
fn empty(list: *mut c_void, view: usize) {
    // SAFETY: the list is a live ID3D12GraphicsCommandList open for recording.
    let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
    // SAFETY: the picture is in the state to be written, and no area means all of it.
    unsafe {
        (table.clear_depth_stencil_view)(
            list,
            view,
            D3D12_CLEAR_FLAG_DEPTH,
            0.0,
            0,
            0,
            ptr::null(),
        );
    }
}

fn place_of(first: usize, step: usize, number: u32) -> usize {
    first + step * usize::try_from(number).unwrap_or_default()
}

/// The texture with all pictures, ready to be read.
fn pictures(device: *mut c_void, room: Room) -> Option<Owned> {
    let heap = D3d12HeapProperties {
        kind: D3D12_HEAP_TYPE_DEFAULT,
        ..D3d12HeapProperties::default()
    };
    let desc = D3d12ResourceDesc {
        dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        width: u64::from(room.size),
        height: room.size,
        depth_or_array_size: u16::try_from(room.pictures).ok()?,
        mip_levels: 1,
        format: DXGI_FORMAT_R16_TYPELESS,
        sample_desc: ONE_SAMPLE,
        layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        flags: D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL,
        ..D3d12ResourceDesc::default()
    };
    let clear = D3d12DepthClearValue {
        format: DXGI_FORMAT_D16_UNORM,
        ..D3d12DepthClearValue::default()
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the heap properties, the description, the clear value, the id and the out pointer outlive the call.
    let result = unsafe {
        (table.create_committed_resource)(
            device,
            &raw const heap,
            0,
            &raw const desc,
            READ,
            (&raw const clear).cast(),
            &IID_ID3D12_RESOURCE,
            &raw mut out,
        )
    };
    made(result, out)
}

const ONE_SAMPLE: DxgiSampleDesc = DxgiSampleDesc {
    count: 1,
    quality: 0,
};

/// A heap for so many views, one a shader sees where it holds those.
fn heap(device: *mut c_void, kind: i32, count: u32) -> Option<Owned> {
    let flags = if kind == D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV {
        D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE
    } else {
        D3D12_DESCRIPTOR_HEAP_FLAG_NONE
    };
    let desc = D3d12DescriptorHeapDesc {
        kind,
        count,
        flags,
        node_mask: 0,
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the description, the id and the out pointer outlive the call.
    let result = unsafe {
        (table.create_descriptor_heap)(
            device,
            &raw const desc,
            &IID_ID3D12_DESCRIPTOR_HEAP,
            &raw mut out,
        )
    };
    made(result, out)
}

fn made(result: i32, out: *mut c_void) -> Option<Owned> {
    if result < 0 {
        None
    } else {
        Owned::from_out(out)
    }
}

/// Where a heap's first view lies for the processor.
fn processor_start(heap: &Owned) -> usize {
    let mut start = 0;
    // SAFETY: the heap is a live ID3D12DescriptorHeap.
    let table = unsafe { vtbl::<ID3d12DescriptorHeapVtbl>(heap.as_ptr()) };
    // SAFETY: the number outlives the call, which fills it through the hidden return pointer.
    unsafe { (table.get_cpu_start)(heap.as_ptr(), &raw mut start) };
    start
}

/// Where a heap's first view lies for the card.
fn card_start(heap: &Owned) -> u64 {
    let mut start = 0;
    // SAFETY: the heap is a live ID3D12DescriptorHeap.
    let table = unsafe { vtbl::<ID3d12DescriptorHeapVtbl>(heap.as_ptr()) };
    // SAFETY: the number outlives the call, which fills it through the hidden return pointer.
    unsafe { (table.get_gpu_start)(heap.as_ptr(), &raw mut start) };
    start
}

const NO_CODE: D3d12ShaderBytecode = D3d12ShaderBytecode {
    bytes: ptr::null(),
    length: 0,
};

fn code(shader: &'static [u8]) -> D3d12ShaderBytecode {
    if shader.is_empty() {
        return NO_CODE;
    }
    D3d12ShaderBytecode {
        bytes: shader.as_ptr().cast(),
        length: shader.len(),
    }
}

/// Draws depth where it is greater than what is there, which is nearer to
/// the sun.
pub(crate) fn pipeline(device: *mut c_void, signature: &Owned, shaders: &Shaders) -> Option<Owned> {
    let desc = D3d12GraphicsPipelineStateDesc {
        root_signature: signature.as_ptr(),
        vertex_shader: code(shaders.corners),
        pixel_shader: code(shaders.depth),
        domain_shader: NO_CODE,
        hull_shader: NO_CODE,
        geometry_shader: NO_CODE,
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
            depth_clip: 1,
            ..D3d12RasterizerDesc::default()
        },
        depth_stencil: D3d12DepthStencilDesc {
            depth: 1,
            depth_writes: D3D12_DEPTH_WRITE_MASK_ALL,
            depth_compare: D3D12_COMPARISON_FUNC_GREATER,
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
        depth_format: DXGI_FORMAT_D16_UNORM,
        sample_desc: ONE_SAMPLE,
        node_mask: 0,
        cached: NO_CODE,
        flags: 0,
    };
    let mut out = ptr::null_mut();
    // SAFETY: the device is a live ID3D12Device.
    let table = unsafe { vtbl::<ID3d12DeviceVtbl>(device) };
    // SAFETY: the description, the shaders it names, the live root signature, the id and the out pointer outlive the call.
    let result = unsafe {
        (table.create_graphics_pipeline_state)(
            device,
            &raw const desc,
            &IID_ID3D12_PIPELINE_STATE,
            &raw mut out,
        )
    };
    made(result, out)
}
