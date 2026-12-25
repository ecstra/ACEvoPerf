//! Runs the check of single triangles as the mod does, with its own lists and
//! its own recording, on a main pass a test makes up. Where Windows has
//! Direct3D's own checks, a wrong call fails the run.

use std::ffi::CStr;
use std::ptr;

use acevo_sys::d3d12::{
    D3D12_BUFFER_SRV_FLAG_RAW, D3D12_COMMAND_LIST_TYPE_DIRECT,
    D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
    D3D12_MESSAGE_SEVERITY_ERROR, D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_SRV_DIMENSION_BUFFER,
    D3D12_TEXTURE_LAYOUT_UNKNOWN, D3d12BufferViewDesc, D3d12Message, D3d12ResourceDesc,
    DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32_TYPELESS, GetDebugInterface, ID3d12DebugVtbl,
    ID3d12DeviceVtbl, ID3d12GraphicsCommandListVtbl, ID3d12InfoQueueVtbl, IID_ID3D12_DEBUG,
    IID_ID3D12_INFO_QUEUE,
};

use super::{
    Buffer, DescriptorHeap, ONE_SAMPLE, RawEntry, SoftwareGpuError, buffer, d3d12_entry,
    descriptor_heap, device, execute, resource, write_level,
};
use crate::gpu_timer::com::{self, Owned, vtbl};
use crate::pass_draws::{Draw, Indices, Pass, Vertices};
use crate::visible_triangles::{Card, Place, Room, Shaders, Totals, Values};

/// The number of the depth's entry in the table of textures.
pub const DEPTH_TEXTURE: u32 = 1;

/// The bytes of one of the game's commands.
const COMMAND: usize = 32;

/// A main pass, each part in the bytes the game has it in.
#[derive(Clone, Debug)]
pub struct Scene<'a> {
    pub frame: &'a [u8],
    pub pass: &'a [u8],
    /// The picture the pass draws into, and the depth's size and texels, row
    /// by row.
    pub picture: [u32; 2],
    pub depth: ([u32; 2], &'a [f32]),
    pub things: &'a [u8],
    pub models: &'a [Model],
}

/// A model, the command that draws it, and the list its things stand in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub vertices: Vec<u8>,
    pub stride: u32,
    pub indices: Vec<u16>,
    pub list: Vec<u8>,
    pub command: [u32; 8],
}

/// What the check leaves of a draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    /// The commands of its own, each with the corners it draws.
    pub commands: Vec<([u32; 8], Vec<u16>)>,
    /// How many times the game's own draw comes after them.
    pub whole: u32,
}

/// The check on the software graphics card.
pub struct Checker {
    device: Owned,
    queue: Owned,
    card: Card,
    /// The models of the frame before. One that comes again lies where it
    /// did, as in the game.
    models: Vec<(Model, [Buffer; 3])>,
}

impl Checker {
    pub fn new(shaders: &Shaders, room: Room) -> Result<Checker, SoftwareGpuError> {
        check_calls();
        let device = device()?;
        let queue = com::create_queue(device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT)
            .ok_or(SoftwareGpuError::Failed("CreateCommandQueue"))?;
        let card = Card::on(device.clone(), shaders, room)
            .map_err(|error| SoftwareGpuError::Wrong(error.to_string()))?;
        Ok(Checker {
            device,
            queue,
            card,
            models: Vec::new(),
        })
    }

    /// Runs the check of one frame. Answers what it leaves of each model's
    /// draw, and the totals of an earlier frame, once they are there.
    pub fn run(&mut self, scene: &Scene) -> Result<(Vec<Left>, Option<Totals>), SoftwareGpuError> {
        let failed = SoftwareGpuError::Failed;
        let buffer = |bytes: &[u8]| buffer(&self.device, bytes, bytes.len());
        let (frame_values, pass_values) = (buffer(scene.frame)?, buffer(scene.pass)?);
        let things = buffer(scene.things)?;
        let depth = self.depth(scene.depth)?;
        let heap = self.heap(&things, &depth)?;
        let commands: Vec<u8> = scene
            .models
            .iter()
            .flat_map(|model| model.command)
            .flat_map(u32::to_le_bytes)
            .collect();
        let commands = buffer(&commands)?;
        let (frame, totals) = self
            .card
            .open(scene.picture)
            .ok_or(failed("opening a frame"))?;

        let mut models = Vec::new();
        let mut before = std::mem::take(&mut self.models).into_iter();
        for model in scene.models {
            let held = before.next().filter(|(held, _)| held == model);
            models.push(match held {
                Some(held) => held,
                None => (model.clone(), self.hold(model)?),
            });
        }
        let places: Vec<Option<Place>> = models
            .iter()
            .enumerate()
            .map(|(number, (model, own))| {
                let draw = draw(own, model.stride, number);
                frame.take(&draw, commands.object.as_ptr())
            })
            .collect();
        let values = Values {
            frame: frame_values.address,
            pass: pass_values.address,
            things: heap.gpu_start,
            textures: heap.gpu_start,
            heap: heap.object.as_ptr(),
        };
        let recorded = self.card.record(&frame, &values);
        let list = recorded.map_err(|error| {
            SoftwareGpuError::Wrong(self.complaint().unwrap_or_else(|| error.to_string()))
        })?;
        if let Some(list) = list {
            execute(&self.device, &self.queue, list)?;
            self.card
                .sent(&frame, self.queue.as_ptr())
                .map_err(|error| SoftwareGpuError::Wrong(error.to_string()))?;
        }
        let left = self.read(&places)?;
        self.models = models;
        match self.complaint() {
            Some(complaint) => Err(SoftwareGpuError::Wrong(complaint)),
            None => Ok((left, totals)),
        }
    }

    /// The corners, the indices and the list of a model on the card.
    fn hold(&self, model: &Model) -> Result<[Buffer; 3], SoftwareGpuError> {
        let buffer = |bytes: &[u8]| buffer(&self.device, bytes, bytes.len());
        let indices: Vec<u8> = model
            .indices
            .iter()
            .flat_map(|index| index.to_le_bytes())
            .collect();
        Ok([
            buffer(&model.vertices)?,
            buffer(&indices)?,
            buffer(&model.list)?,
        ])
    }

    fn depth(&self, (size, texels): ([u32; 2], &[f32])) -> Result<Owned, SoftwareGpuError> {
        let [width, height] = size;
        let object = resource(
            &self.device,
            &D3d12ResourceDesc {
                dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                width: u64::from(width),
                height,
                depth_or_array_size: 1,
                mip_levels: 1,
                format: DXGI_FORMAT_R32_FLOAT,
                sample_desc: ONE_SAMPLE,
                layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                ..D3d12ResourceDesc::default()
            },
        )?;
        let bytes: Vec<u8> = texels
            .iter()
            .flat_map(|texel| texel.to_le_bytes())
            .collect();
        write_level(&object, 0, (width, height), &bytes)?;
        Ok(object)
    }

    /// A heap with the things' places first and the depth behind them.
    fn heap(&self, things: &Buffer, depth: &Owned) -> Result<DescriptorHeap, SoftwareGpuError> {
        let heap = descriptor_heap(&self.device, 2)?;
        // SAFETY: the device is a live ID3D12Device.
        let table = unsafe { vtbl::<ID3d12DeviceVtbl>(self.device.as_ptr()) };
        let raw = D3d12BufferViewDesc {
            format: DXGI_FORMAT_R32_TYPELESS,
            dimension: D3D12_SRV_DIMENSION_BUFFER,
            mapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            first: 0,
            count: u32::try_from(things.length / 4).unwrap_or(u32::MAX),
            stride: 0,
            flags: D3D12_BUFFER_SRV_FLAG_RAW,
        };
        // SAFETY: the buffer is live and holds this many words, and the place is the heap's first.
        unsafe {
            (table.create_shader_resource_view)(
                self.device.as_ptr(),
                things.object.as_ptr(),
                (&raw const raw).cast(),
                heap.cpu_start,
            );
        }
        // SAFETY: the call only answers the step between two places of a heap.
        let step = unsafe {
            (table.get_descriptor_size)(
                self.device.as_ptr(),
                D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            )
        };
        // SAFETY: the texture is live, and the place is the second of the heap's two.
        unsafe {
            (table.create_shader_resource_view)(
                self.device.as_ptr(),
                depth.as_ptr(),
                ptr::null(),
                heap.cpu_start + step as usize,
            );
        }
        Ok(heap)
    }

    /// Copies the check's lists to where the processor reads them.
    fn read(&self, places: &[Option<Place>]) -> Result<Vec<Left>, SoftwareGpuError> {
        let failed = SoftwareGpuError::Failed;
        let allocator = com::create_allocator(self.device.as_ptr(), D3D12_COMMAND_LIST_TYPE_DIRECT)
            .ok_or(failed("CreateCommandAllocator"))?;
        let list = com::create_list(
            self.device.as_ptr(),
            D3D12_COMMAND_LIST_TYPE_DIRECT,
            allocator.as_ptr(),
        )
        .ok_or(failed("CreateCommandList"))?;
        if !com::reopen(list.as_ptr(), allocator.as_ptr()) {
            return Err(failed("Reset"));
        }
        let mut copies = Vec::new();
        for (from, bytes) in self.card.lists() {
            let length = usize::try_from(bytes).unwrap_or(usize::MAX);
            let to = buffer(&self.device, &[], length)?;
            // SAFETY: the list is a live ID3D12GraphicsCommandList.
            let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list.as_ptr()) };
            // SAFETY: both buffers are live and hold this many bytes.
            unsafe {
                (table.copy_buffer_region)(list.as_ptr(), to.object.as_ptr(), 0, from, 0, bytes);
            }
            copies.push(to);
        }
        if !com::close(list.as_ptr()) {
            return Err(failed("Close"));
        }
        execute(&self.device, &self.queue, list.as_ptr())?;
        let lists: Vec<Vec<u8>> = copies.iter().map(Buffer::bytes).collect();
        let [corners, drawn, counts] = lists.as_slice() else {
            return Err(failed("reading the lists"));
        };
        let corners: Vec<u16> = corners
            .as_chunks()
            .0
            .iter()
            .map(|&bytes| u16::from_le_bytes(bytes))
            .collect();
        let (drawn, counts) = (words(drawn), words(counts));
        let left = places.iter().map(|place| {
            let Some(place) = place else {
                // the game's own draw was never replaced
                return Some(Left {
                    commands: Vec::new(),
                    whole: 1,
                });
            };
            // the totals stand before the counts of the draws
            let number = place.number as usize;
            let [count, whole] = [8, 9].map(|at| counts.get(at + number * 2).copied());
            let commands = drawn
                .get(place.first as usize * COMMAND / 4..)?
                .as_chunks::<8>()
                .0
                .iter()
                .take(count? as usize)
                .map(|command| {
                    let [_, _, count, _, first, ..] = command.map(|word| word as usize);
                    Some((*command, corners.get(first..first + count)?.to_vec()))
                })
                .collect::<Option<Vec<_>>>()?;
            Some(Left {
                commands,
                whole: whole?,
            })
        });
        left.collect::<Option<Vec<_>>>()
            .ok_or(failed("reading a draw's commands"))
    }

    /// The first wrong call Direct3D's own checks found, where they run.
    fn complaint(&self) -> Option<String> {
        let queue = com::query(self.device.as_ptr(), &IID_ID3D12_INFO_QUEUE)?;
        // SAFETY: the object is a live ID3D12InfoQueue.
        let table = unsafe { vtbl::<ID3d12InfoQueueVtbl>(queue.as_ptr()) };
        // SAFETY: the call only counts the messages.
        let count = unsafe { (table.get_count)(queue.as_ptr()) };
        (0..count).find_map(|index| {
            let mut length = 0;
            // SAFETY: with no place for the message the call only answers its length.
            let result = unsafe {
                (table.get_message)(queue.as_ptr(), index, ptr::null_mut(), &raw mut length)
            };
            if result < 0 || length < size_of::<D3d12Message>() {
                return None;
            }
            let mut room = vec![0_u64; length.div_ceil(8)];
            let message = room.as_mut_ptr().cast::<D3d12Message>();
            // SAFETY: the room is as long as the call asked for, and lies as the message has to.
            let result =
                unsafe { (table.get_message)(queue.as_ptr(), index, message, &raw mut length) };
            if result < 0 {
                return None;
            }
            // SAFETY: the call filled the message.
            let message = unsafe { message.read() };
            if message.severity > D3D12_MESSAGE_SEVERITY_ERROR {
                return None;
            }
            // SAFETY: the text ends in a NUL and lies in the room above.
            let text = unsafe { CStr::from_ptr(message.text) };
            Some(text.to_string_lossy().into_owned())
        })
    }
}

/// The words of a list.
fn words(bytes: &[u8]) -> Vec<u32> {
    let chunks = bytes.as_chunks().0.iter();
    chunks.map(|&bytes| u32::from_le_bytes(bytes)).collect()
}

/// The draw of a model whose command stands at this number. It says it has as
/// many triangles as the check asks for, whatever the model has.
fn draw([vertices, indices, list]: &[Buffer; 3], stride: u32, number: usize) -> Draw {
    Draw {
        pass: Pass {
            kind: 10,
            picture: [0; 4],
        },
        indices: Indices {
            at: indices.address,
            bytes: 600,
            format: 57,
        },
        model: Vertices {
            at: vertices.address,
            bytes: 0,
            stride,
        },
        things: Vertices {
            at: list.address,
            bytes: 0,
            stride: 8,
        },
        at: (number * COMMAND) as u64,
        most: 1,
    }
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
