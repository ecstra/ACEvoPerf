//! Keeps the still things of a shadow picture as the mod does, with its own
//! steps and its own recording, in a pass a test makes up. Where Windows has
//! Direct3D's own checks, a wrong call fails the run.

use std::ffi::c_void;
use std::ptr;

use acevo_sys::d3d12::drawing::{
    D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
    DXGI_FORMAT_R16_TYPELESS,
};
use acevo_sys::d3d12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_RESOURCE_STATE_COPY_SOURCE,
    D3D12_RESOURCE_STATE_DEPTH_WRITE, D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
    D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, D3D12_TEXTURE_DATA_PITCH_ALIGNMENT, D3d12CopyPlace,
    D3d12PlacedFootprint, D3d12TextureCopyLocation, D3d12TransitionBarrier,
    ID3d12GraphicsCommandListVtbl,
};

use super::triangles::{Recorded, check_calls, complaint, recorded};
use super::{SoftwareGpuError, device, execute};
use crate::gpu_timer::com::{self, Owned};
use crate::still_shadows::{Card, Counted, Part, Room, Shaders, Step, depth_pipeline};

/// The corners of a plate, two triangles.
const PLATE_CORNERS: u32 = 6;

/// How a pass is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// As the game does without the mod.
    Whole,
    /// What stands still is drawn anew and kept.
    Anew,
    /// What is kept is used.
    Kept,
}

/// A plate that faces the sun. It covers these texels, left, top, right and
/// bottom, and a greater depth is nearer to the sun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    pub covers: [u32; 4],
    pub depth: f32,
    pub moves: bool,
}

/// The mod's pictures and the game's on the software graphics card.
pub struct Keeper {
    device: Owned,
    queue: Owned,
    own: Card,
    /// Stands in for the game's pictures, which are made the same way.
    game_s: Card,
    signature: Owned,
    pipeline: Owned,
    room: Room,
}

impl Keeper {
    /// `plate` is the compiled shader that places the corners of a plate.
    pub fn new(
        shaders: &Shaders,
        plate: &'static [u8],
        pictures: u32,
        size: u32,
    ) -> Result<Keeper, SoftwareGpuError> {
        let failed = SoftwareGpuError::Failed;
        check_calls();
        let device = device()?;
        let queue = com::create_queue(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT)
            .ok_or(failed("CreateCommandQueue"))?;
        let room = Room { pictures, size };
        let card = || {
            Card::on(&device, shaders, room).map_err(|error| {
                let why = complaint(&device).unwrap_or_else(|| error.to_string());
                SoftwareGpuError::Wrong(why)
            })
        };
        let (own, game_s) = (card()?, card()?);
        let signature = com::create_root_signature(device.as_ptr(), plate)
            .ok_or(failed("CreateRootSignature"))?;
        let shaders = Shaders {
            corners: plate,
            depth: &[],
        };
        let pipeline = depth_pipeline(device.as_ptr(), &signature, &shaders)
            .ok_or(failed("CreateGraphicsPipelineState"))?;
        Ok(Keeper {
            device,
            queue,
            own,
            game_s,
            signature,
            pipeline,
            room,
        })
    }

    /// Draws a pass of a picture, each piece into a list of its own, all of
    /// which go in one call. Answers what the game's picture holds then, row
    /// by row.
    pub fn draw(
        &self,
        picture: u32,
        way: Way,
        pieces: &[&[Plate]],
    ) -> Result<Vec<u16>, SoftwareGpuError> {
        let mut lists = Vec::new();
        for (number, plates) in pieces.iter().enumerate() {
            let (first, last) = (number == 0, number + 1 == pieces.len());
            let part = match way {
                Way::Whole => None,
                Way::Anew => Some(Part::new(true, first, last)),
                Way::Kept => Some(Part::new(false, first, last)),
            };
            let piece = recorded(&self.device, |list, table| {
                self.piece(list, table, picture, (part, first), plates);
            });
            lists.push(piece.map_err(|error| self.wrong(error))?);
        }
        let all: Vec<_> = lists.iter().map(|own| own.list.as_ptr()).collect();
        execute(&self.device, &self.queue, &all)?;
        let held = self.read(picture)?;
        match complaint(&self.device) {
            Some(why) => Err(SoftwareGpuError::Wrong(why)),
            None => Ok(held),
        }
    }

    /// What Direct3D's own checks say of a failure, where they say anything.
    fn wrong(&self, error: SoftwareGpuError) -> SoftwareGpuError {
        complaint(&self.device).map_or(error, SoftwareGpuError::Wrong)
    }

    /// Tells a list what the game would and what the mod does.
    fn piece(
        &self,
        list: *mut c_void,
        table: &ID3d12GraphicsCommandListVtbl,
        picture: u32,
        (mut part, first): (Option<Part>, bool),
        plates: &[Plate],
    ) {
        let (_, view) = self.game_s.seen(picture);
        let take = |step: Option<Step>| {
            if let Some(step) = step {
                self.own.step(list, step, picture, view);
            }
        };
        if first {
            // the game empties its picture the same way
            self.game_s.step(list, Step::Open, picture, view);
        }
        self.game_s.step(list, Step::IntoGame, picture, view);
        let size = u16::try_from(self.room.size).unwrap_or(u16::MAX);
        let viewport = [0.0, 0.0, f32::from(size), f32::from(size), 0.0, 1.0];
        // SAFETY: one viewport that outlives the call.
        unsafe { (table.rs_set_viewports)(list, 1, &raw const viewport) };
        let area = [0, 0, i32::from(size), i32::from(size)];
        // SAFETY: as above, one area.
        unsafe { (table.rs_set_scissor_rects)(list, 1, &raw const area) };
        take(part.as_mut().and_then(Part::targets));
        for plate in plates {
            let step = match part.as_mut() {
                None => None,
                Some(part) if plate.moves => part.single(),
                Some(part) => match part.counted() {
                    Counted::LeftOut => continue,
                    Counted::Drawn(step) => step,
                },
            };
            take(step);
            self.plate(list, table, plate);
        }
        take(part.as_mut().and_then(Part::ends));
    }

    fn plate(&self, list: *mut c_void, table: &ID3d12GraphicsCommandListVtbl, plate: &Plate) {
        // SAFETY: the root signature outlives the list, which runs before this keeper goes.
        unsafe { (table.set_graphics_root_signature)(list, self.signature.as_ptr()) };
        // SAFETY: as above, for the pipeline that was made with it.
        unsafe { (table.set_pipeline_state)(list, self.pipeline.as_ptr()) };
        // SAFETY: a list of triangles, as the pipeline takes them.
        unsafe { (table.ia_set_primitive_topology)(list, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST) };
        let size = u16::try_from(self.room.size).unwrap_or(u16::MAX);
        let along =
            |texel: u32| f32::from(u16::try_from(texel).unwrap_or(u16::MAX)) / f32::from(size);
        let [left, top, right, bottom] = plate.covers.map(along);
        let values = [
            left * 2.0 - 1.0,
            1.0 - top * 2.0,
            right * 2.0 - 1.0,
            1.0 - bottom * 2.0,
            plate.depth,
        ];
        for (place, value) in (0..).zip(values) {
            // SAFETY: the parameter has room for these five constants.
            unsafe { (table.set_graphics_root_32bit_constant)(list, 0, value.to_bits(), place) };
        }
        // SAFETY: the shader makes the corners from their numbers alone.
        unsafe { (table.draw_instanced)(list, PLATE_CORNERS, 1, 0, 0) };
    }

    /// Copies the game's picture to where the processor reads it, and leaves
    /// it as the next frame finds it.
    fn read(&self, picture: u32) -> Result<Vec<u16>, SoftwareGpuError> {
        let (texture, _) = self.game_s.seen(picture);
        let width = self.room.size;
        let pitch = (width * 2).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
        let rows = com::create_readback(self.device.as_ptr(), u64::from(pitch * width))
            .ok_or(SoftwareGpuError::Failed("CreateCommittedResource"))?;
        let to = D3d12TextureCopyLocation {
            resource: rows.as_ptr(),
            kind: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            place: D3d12CopyPlace {
                footprint: D3d12PlacedFootprint {
                    offset: 0,
                    format: DXGI_FORMAT_R16_TYPELESS,
                    width,
                    height: width,
                    depth: 1,
                    row_pitch: pitch,
                },
            },
        };
        let from = D3d12TextureCopyLocation {
            resource: texture,
            kind: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            place: D3d12CopyPlace {
                subresource: picture,
            },
        };
        let change = |before, after| D3d12TransitionBarrier {
            kind: 0,
            flags: 0,
            resource: texture,
            subresource: picture,
            before,
            after,
        };
        let copied = change(
            D3D12_RESOURCE_STATE_DEPTH_WRITE,
            D3D12_RESOURCE_STATE_COPY_SOURCE,
        );
        let rested = change(
            D3D12_RESOURCE_STATE_COPY_SOURCE,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
        );
        let Recorded { list, .. } = &recorded(&self.device, |list, table| {
            // SAFETY: a plain transition of a live texture out of the state the pass leaves it in.
            unsafe { (table.resource_barrier)(list, 1, &raw const copied) };
            // SAFETY: both places outlive the call, and the buffer holds every row of the picture.
            unsafe {
                (table.copy_texture_region)(
                    list,
                    &raw const to,
                    0,
                    0,
                    0,
                    &raw const from,
                    ptr::null(),
                );
            }
            // SAFETY: as above.
            unsafe { (table.resource_barrier)(list, 1, &raw const rested) };
        })?;
        execute(&self.device, &self.queue, &[list.as_ptr()])?;
        let bytes = (pitch * width) as usize;
        let data = com::map(rows.as_ptr(), bytes)
            .ok_or(SoftwareGpuError::Failed("Map"))?
            .cast::<u8>();
        // SAFETY: the mapping holds this many bytes for as long as the buffer lives, and the copy has finished.
        let held = unsafe { std::slice::from_raw_parts(data.as_ptr(), bytes) };
        Ok(held
            .chunks_exact(pitch as usize)
            .flat_map(|row| row.as_chunks::<2>().0.iter().take(width as usize))
            .map(|&texel| u16::from_le_bytes(texel))
            .collect())
    }
}
