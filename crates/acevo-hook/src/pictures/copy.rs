//! Copies a finished picture into memory the processor reads, with a short
//! command list of its own on the queue the picture was drawn on. The card
//! copies it after everything the game asked before, and nobody waits.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use acevo_core::bmp::Picture;
use acevo_sys::d3d12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_PRESENT,
    D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
    D3D12_TEXTURE_DATA_PITCH_ALIGNMENT, D3d12CopyPlace, D3d12PlacedFootprint, D3d12ResourceDesc,
    D3d12TextureCopyLocation, D3d12TransitionBarrier, ID3d12CommandQueueVtbl,
    ID3d12GraphicsCommandListVtbl, ID3d12ResourceVtbl,
};

use super::texels::{Kind, TEXEL};
use crate::gpu_timer::com::{self, Owned, vtbl};

/// Why there is no picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PictureError {
    #[error("the picture before was not read yet")]
    Busy,
    #[error("the renderer's {0} was not where the mod looks for it")]
    Missing(&'static str),
    #[error("the picture's format {0} is none the mod reads")]
    Format(u32),
    #[error("Direct3D failed at {0}")]
    Failed(&'static str),
}

/// How a picture lies in the memory it is copied to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    width: u32,
    height: u32,
    format: u32,
    kind: Kind,
    /// The bytes from one row to the next.
    row: u32,
    bytes: usize,
}

impl Shape {
    fn of(desc: &D3d12ResourceDesc) -> Result<Shape, PictureError> {
        let kind = Kind::of(desc.format).ok_or(PictureError::Format(desc.format))?;
        let size = || {
            let width = u32::try_from(desc.width).ok()?;
            let row = width
                .checked_mul(u32::try_from(TEXEL).ok()?)?
                .checked_next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT)?;
            let bytes = usize::try_from(row.checked_mul(desc.height)?).ok()?;
            Some((width, row, bytes))
        };
        let (width, row, bytes) = size().ok_or(PictureError::Failed("the picture's size"))?;
        Ok(Shape {
            width,
            height: desc.height,
            format: desc.format,
            kind,
            row,
            bytes,
        })
    }

    fn footprint(&self) -> D3d12PlacedFootprint {
        D3d12PlacedFootprint {
            offset: 0,
            format: self.format,
            width: self.width,
            height: self.height,
            depth: 1,
            row_pitch: self.row,
        }
    }
}

/// The memory a picture is copied to.
struct Landing {
    object: Owned,
    data: NonNull<u64>,
    shape: Shape,
}

// SAFETY: the memory is mapped for good and belongs to the object beside it, which is free threaded, and only the one who holds the copier reads it.
unsafe impl Send for Landing {}

impl Landing {
    fn new(device: &Owned, shape: Shape) -> Result<Landing, PictureError> {
        let object = u64::try_from(shape.bytes)
            .ok()
            .and_then(|bytes| com::create_readback(device.as_ptr(), bytes))
            .ok_or(PictureError::Failed("CreateCommittedResource"))?;
        let data = com::map(object.as_ptr(), shape.bytes).ok_or(PictureError::Failed("Map"))?;
        Ok(Landing {
            object,
            data,
            shape,
        })
    }
}

/// Copies one picture at a time.
pub(super) struct Copier {
    device: Owned,
    allocator: Owned,
    list: Owned,
    fence: Owned,
    /// What the fence reads once the last copy is done.
    asked: u64,
    landing: Option<Landing>,
}

impl Copier {
    /// Makes what a copy needs on the device `picture` lies on.
    pub(super) fn new(picture: &Owned) -> Result<Copier, PictureError> {
        let device = com::device_of(picture.as_ptr()).ok_or(PictureError::Failed("GetDevice"))?;
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let allocator = com::create_allocator(device.as_ptr(), kind)
            .ok_or(PictureError::Failed("CreateCommandAllocator"))?;
        let list = com::create_list(device.as_ptr(), kind, allocator.as_ptr())
            .ok_or(PictureError::Failed("CreateCommandList"))?;
        let fence =
            com::create_fence(device.as_ptr()).ok_or(PictureError::Failed("CreateFence"))?;
        Ok(Copier {
            device,
            allocator,
            list,
            fence,
            asked: 0,
            landing: None,
        })
    }

    /// Whether the card is done with the last copy.
    pub(super) fn is_done(&self) -> bool {
        com::completed(self.fence.as_ptr()) >= self.asked
    }

    /// Has `queue` copy `picture`, a live texture of one level in the state
    /// Windows takes a finished picture in.
    pub(super) fn start(
        &mut self,
        queue: *mut c_void,
        picture: &Owned,
    ) -> Result<(), PictureError> {
        if !self.is_done() {
            return Err(PictureError::Busy);
        }
        let shape = Shape::of(&description(picture))?;
        let landing = match self.landing.take() {
            Some(landing) if landing.shape == shape => landing,
            _ => Landing::new(&self.device, shape)?,
        };
        let copied = self.copy(queue, picture, &landing);
        self.landing = Some(landing);
        copied
    }

    fn copy(
        &mut self,
        queue: *mut c_void,
        picture: &Owned,
        landing: &Landing,
    ) -> Result<(), PictureError> {
        if !com::reset_allocator(self.allocator.as_ptr()) {
            return Err(PictureError::Failed("resetting the allocator"));
        }
        let list = self.list.as_ptr();
        if !com::reopen(list, self.allocator.as_ptr()) {
            return Err(PictureError::Failed("Reset"));
        }
        // SAFETY: the list is a live ID3D12GraphicsCommandList.
        let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
        let into = |before, after| D3d12TransitionBarrier {
            kind: 0,
            flags: 0,
            resource: picture.as_ptr(),
            subresource: 0,
            before,
            after,
        };
        let there = into(
            D3D12_RESOURCE_STATE_PRESENT,
            D3D12_RESOURCE_STATE_COPY_SOURCE,
        );
        let back = into(
            D3D12_RESOURCE_STATE_COPY_SOURCE,
            D3D12_RESOURCE_STATE_PRESENT,
        );
        let from = D3d12TextureCopyLocation {
            resource: picture.as_ptr(),
            kind: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            place: D3d12CopyPlace { subresource: 0 },
        };
        let to = D3d12TextureCopyLocation {
            resource: landing.object.as_ptr(),
            kind: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            place: D3d12CopyPlace {
                footprint: landing.shape.footprint(),
            },
        };
        // SAFETY: one plain transition of a live texture out of the state it is in, which outlives the call.
        unsafe { (table.resource_barrier)(list, 1, &raw const there) };
        // SAFETY: both places outlive the call, the buffer holds every row of the footprint in the state a copy writes to, and no box asks for the whole texture.
        unsafe {
            (table.copy_texture_region)(list, &raw const to, 0, 0, 0, &raw const from, ptr::null());
        }
        // SAFETY: as the first, back to the state it came in.
        unsafe { (table.resource_barrier)(list, 1, &raw const back) };
        if !com::close(list) {
            return Err(PictureError::Failed("Close"));
        }
        // SAFETY: the queue is a live ID3D12CommandQueue.
        let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue) };
        // SAFETY: one closed list of the queue's own device and kind, in an array that outlives the call.
        unsafe { (table.execute_command_lists)(queue, 1, &raw const list) };
        self.asked = self.asked.saturating_add(1);
        if com::signal(queue, self.fence.as_ptr(), self.asked) {
            Ok(())
        } else {
            Err(PictureError::Failed("Signal"))
        }
    }

    /// The picture copied last, once the card is done with it.
    pub(super) fn picture(&self) -> Option<Picture> {
        let landing = self.landing.as_ref().filter(|_| self.is_done())?;
        let shape = &landing.shape;
        let data = landing.data.as_ptr().cast::<u8>().cast_const();
        // SAFETY: the memory is mapped for good with this many bytes, and the card, the only one who writes there, is done.
        let bytes = unsafe { std::slice::from_raw_parts(data, shape.bytes) };
        let width = usize::try_from(shape.width).ok()?;
        let texels = bytes
            .chunks(usize::try_from(shape.row).ok()?)
            .flat_map(|row| row.as_chunks::<TEXEL>().0.iter().take(width))
            .flat_map(|&texel| shape.kind.colours(texel))
            .collect();
        Some(Picture {
            width,
            height: usize::try_from(shape.height).ok()?,
            texels,
        })
    }
}

fn description(texture: &Owned) -> D3d12ResourceDesc {
    let mut desc = D3d12ResourceDesc::default();
    // SAFETY: the texture is a live ID3D12Resource.
    let table = unsafe { vtbl::<ID3d12ResourceVtbl>(texture.as_ptr()) };
    // SAFETY: the struct outlives the call, which fills it through the hidden return pointer.
    unsafe { (table.get_desc)(texture.as_ptr(), &raw mut desc) };
    desc
}

#[cfg(test)]
mod tests {
    use acevo_sys::d3d12::{
        D3D12_RESOURCE_DIMENSION_TEXTURE2D, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R32_FLOAT,
        DxgiSampleDesc,
    };

    use super::*;
    use crate::software_gpu;

    /// A texture on the software card whose texels are numbered along each
    /// row and down.
    fn texture(device: &Owned, width: u32, height: u32, format: u32) -> Owned {
        let texels: Vec<u8> = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| [x, y, x + y, 255].map(|value| u8::try_from(value % 256).unwrap()))
            .collect();
        let desc = D3d12ResourceDesc {
            dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            width: u64::from(width),
            height,
            depth_or_array_size: 1,
            mip_levels: 1,
            format,
            sample_desc: DxgiSampleDesc {
                count: 1,
                quality: 0,
            },
            ..D3d12ResourceDesc::default()
        };
        let object = software_gpu::resource(device, &desc).unwrap();
        software_gpu::write_level(&object, 0, (width, height), &texels).unwrap();
        object
    }

    fn copied(copier: &mut Copier, queue: &Owned, texture: &Owned) -> Picture {
        copier.start(queue.as_ptr(), texture).unwrap();
        let started = std::time::Instant::now();
        while !copier.is_done() {
            assert!(started.elapsed().as_secs() < 10, "the card never finished");
            std::thread::yield_now();
        }
        copier.picture().unwrap()
    }

    #[test]
    fn a_picture_comes_back_from_the_card_texel_by_texel() {
        let device = software_gpu::device().unwrap();
        let queue = com::create_queue(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
        // the second is no whole number of the steps a row fills up to, and the third is the first again
        let sizes = [(64, 16), (100, 30), (64, 16)];
        let first = texture(&device, 64, 16, DXGI_FORMAT_R8G8B8A8_UNORM);
        let mut copier = Copier::new(&first).unwrap();
        assert_eq!(copier.picture(), None);
        for (width, height) in sizes {
            let texture = texture(&device, width, height, DXGI_FORMAT_R8G8B8A8_UNORM);
            let picture = copied(&mut copier, &queue, &texture);
            let expected: Vec<u8> = (0..height)
                .flat_map(|y| (0..width).map(move |x| (x, y)))
                .flat_map(|(x, y)| [x + y, y, x].map(|value| u8::try_from(value).unwrap()))
                .collect();
            assert_eq!(
                (picture.width, picture.height),
                (width as usize, height as usize)
            );
            assert!(picture.texels == expected, "{width} by {height}");
        }
    }

    #[test]
    fn pictures_of_one_size_land_in_the_same_memory() {
        let device = software_gpu::device().unwrap();
        let queue = com::create_queue(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
        let picture = texture(&device, 32, 8, DXGI_FORMAT_R8G8B8A8_UNORM);
        let mut copier = Copier::new(&picture).unwrap();
        let mut objects = Vec::new();
        for _ in 0..2 {
            copied(&mut copier, &queue, &picture);
            // kept alive, so new memory could not lie in the same place
            let object = copier.landing.as_ref().unwrap().object.as_ptr();
            objects.push(Owned::add_ref(NonNull::new(object).unwrap()));
        }
        assert_eq!(objects[0].as_ptr(), objects[1].as_ptr());
    }

    #[test]
    fn a_format_nobody_reads_is_refused_and_the_next_picture_still_comes() {
        let device = software_gpu::device().unwrap();
        let queue = com::create_queue(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
        let depth = texture(&device, 16, 16, DXGI_FORMAT_R32_FLOAT);
        let mut copier = Copier::new(&depth).unwrap();
        assert_eq!(
            copier.start(queue.as_ptr(), &depth),
            Err(PictureError::Format(DXGI_FORMAT_R32_FLOAT))
        );
        let texture = texture(&device, 16, 16, DXGI_FORMAT_R8G8B8A8_UNORM);
        assert_eq!(copied(&mut copier, &queue, &texture).width, 16);
    }
}
