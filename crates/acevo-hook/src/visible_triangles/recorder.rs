//! The calls the check records into a list.

use std::ffi::c_void;
use std::ptr;

use acevo_sys::d3d12::{
    D3D12_RESOURCE_BARRIER_TYPE_UAV, D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
    D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, D3d12CopyPlace, D3d12IndexBufferView,
    D3d12PlacedFootprint, D3d12TextureCopyLocation, D3d12TransitionBarrier, DXGI_FORMAT_R32_FLOAT,
    ID3d12GraphicsCommandListVtbl,
};

use super::plan::row_bytes;
use crate::gpu_timer::com::{Owned, vtbl};

/// Every resource of a barrier's.
const ALL_OF_IT: u32 = u32::MAX;

/// Where both root signatures of the check have the constants.
pub(super) const CONSTANTS: u32 = 0;

/// A live `ID3D12GraphicsCommandList` that is open for recording, the
/// check's own or the one the game is recording on this thread. Every object
/// and address handed to it has to live until the card is done with the list.
#[derive(Clone, Copy)]
pub(super) struct Recorder {
    list: *mut c_void,
    table: &'static ID3d12GraphicsCommandListVtbl,
}

impl Recorder {
    pub(super) fn of(list: *mut c_void) -> Recorder {
        // SAFETY: the list is a live ID3D12GraphicsCommandList, as whoever hands it over says.
        let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
        Recorder { list, table }
    }

    pub(super) fn set_heap(self, heap: *mut c_void) {
        // SAFETY: one live heap a shader may see, in an array that outlives the call.
        unsafe { (self.table.set_descriptor_heaps)(self.list, 1, &raw const heap) };
    }

    pub(super) fn set_root(self, root: *mut c_void) {
        // SAFETY: the root signature is live.
        unsafe { (self.table.set_compute_root_signature)(self.list, root) };
    }

    pub(super) fn set_pipeline(self, pipeline: &Owned) {
        // SAFETY: the pipeline is live and made with the root signature set before.
        unsafe { (self.table.set_pipeline_state)(self.list, pipeline.as_ptr()) };
    }

    /// Sets the first of the constants, eight in `check.hlsl` and four in
    /// `gather.hlsl`.
    pub(super) fn set_constants(self, values: &[u32]) {
        let count = u32::try_from(values.len()).unwrap_or_default();
        // SAFETY: the parameter has room for that many constants, no less than are ever set, and they outlive the call.
        unsafe {
            (self.table.set_compute_root_32bit_constants)(
                self.list,
                CONSTANTS,
                count,
                values.as_ptr().cast(),
                0,
            );
        }
    }

    pub(super) fn set_values(self, parameter: u32, at: u64) {
        // SAFETY: the parameter is a constant buffer's in the root signature set before.
        unsafe { (self.table.set_compute_root_constant_buffer_view)(self.list, parameter, at) };
    }

    pub(super) fn set_input(self, parameter: u32, at: u64) {
        // SAFETY: the parameter is an input's in the root signature set before.
        unsafe { (self.table.set_compute_root_shader_resource_view)(self.list, parameter, at) };
    }

    pub(super) fn set_output(self, parameter: u32, at: u64) {
        // SAFETY: the parameter is an output's in the root signature set before.
        unsafe { (self.table.set_compute_root_unordered_access_view)(self.list, parameter, at) };
    }

    pub(super) fn set_table(self, parameter: u32, at: u64) {
        // SAFETY: the parameter is a table's in the root signature set before, and the table lies in the heap set before.
        unsafe { (self.table.set_compute_root_descriptor_table)(self.list, parameter, at) };
    }

    pub(super) fn dispatch(self, across: u32, down: u32) {
        // SAFETY: the pipeline and all it reads and writes are set.
        unsafe { (self.table.dispatch)(self.list, across, down, 1) };
    }

    pub(super) fn set_indices(self, view: &D3d12IndexBufferView) {
        // SAFETY: the view names a live buffer and outlives the call.
        unsafe { (self.table.ia_set_index_buffer)(self.list, view) };
    }

    /// Runs up to `most` commands that lie at the first place, as many as
    /// stand at the second.
    pub(super) fn execute(
        self,
        signature: *mut c_void,
        most: u32,
        (commands, at): (*mut c_void, u64),
        (counts, count_at): (*mut c_void, u64),
    ) {
        // SAFETY: the signature and both buffers are live, and the buffers hold this many commands and the count from these places on.
        unsafe {
            (self.table.execute_indirect)(
                self.list, signature, most, commands, at, counts, count_at,
            );
        }
    }

    pub(super) fn copy(
        self,
        (to, to_at): (*mut c_void, u64),
        (from, from_at): (*mut c_void, u64),
        bytes: u64,
    ) {
        // SAFETY: both buffers are live and hold this many bytes from these places on.
        unsafe { (self.table.copy_buffer_region)(self.list, to, to_at, from, from_at, bytes) };
    }

    /// Copies all of a depth of this size into a buffer, row by row.
    pub(super) fn copy_depth(
        self,
        rows: *mut c_void,
        depth: *mut c_void,
        [width, height]: [u32; 2],
    ) {
        let to = D3d12TextureCopyLocation {
            resource: rows,
            kind: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            place: D3d12CopyPlace {
                footprint: D3d12PlacedFootprint {
                    offset: 0,
                    format: DXGI_FORMAT_R32_FLOAT,
                    width,
                    height,
                    depth: 1,
                    row_pitch: row_bytes(width),
                },
            },
        };
        let from = D3d12TextureCopyLocation {
            resource: depth,
            kind: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            place: D3d12CopyPlace { subresource: 0 },
        };
        // SAFETY: both places outlive the call, the texture is live and of this size, and the buffer holds all of its rows.
        unsafe {
            (self.table.copy_texture_region)(
                self.list,
                &raw const to,
                0,
                0,
                0,
                &raw const from,
                ptr::null(),
            );
        }
    }

    /// Changes resources from one state to another, each named with both.
    pub(super) fn change<const N: usize>(self, changes: &[(*mut c_void, (i32, i32)); N]) {
        self.barrier(
            &changes.map(|(resource, (before, after))| D3d12TransitionBarrier {
                kind: 0,
                flags: 0,
                resource,
                subresource: ALL_OF_IT,
                before,
                after,
            }),
        );
    }

    /// Has all that comes next see what shaders wrote before.
    pub(super) fn wait_for_writes(self) {
        self.barrier(&[D3d12TransitionBarrier {
            kind: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            flags: 0,
            resource: ptr::null_mut(),
            subresource: 0,
            before: 0,
            after: 0,
        }]);
    }

    fn barrier(self, barriers: &[D3d12TransitionBarrier]) {
        let count = u32::try_from(barriers.len()).unwrap_or_default();
        // SAFETY: this many barriers in an array that outlives the call, each of a live resource that is in the state it names, or of none.
        unsafe { (self.table.resource_barrier)(self.list, count, barriers.as_ptr()) };
    }
}
