//! Runs the check of single triangles as the mod does, with its own lists and
//! its own recording, on a frame a test makes up. Where Windows has
//! Direct3D's own checks, a wrong call fails the run.

use std::ffi::{CStr, c_void};
use std::ptr;
use std::rc::Rc;

use acevo_sys::d3d12::{
    D3D12_BUFFER_SRV_FLAG_RAW, D3D12_COMMAND_LIST_TYPE_DIRECT,
    D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
    D3D12_HEAP_TYPE_DEFAULT, D3D12_MESSAGE_SEVERITY_ERROR, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL, D3D12_RESOURCE_STATE_COPY_DEST,
    D3D12_RESOURCE_STATE_DEPTH_WRITE, D3D12_SRV_DIMENSION_BUFFER,
    D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
    D3D12_TEXTURE_DATA_PITCH_ALIGNMENT, D3D12_TEXTURE_LAYOUT_UNKNOWN, D3d12BufferViewDesc,
    D3d12CopyPlace, D3d12HeapProperties, D3d12Message, D3d12PlacedFootprint, D3d12ResourceDesc,
    D3d12TextureCopyLocation, D3d12TransitionBarrier, DXGI_FORMAT_R32_FLOAT,
    DXGI_FORMAT_R32_TYPELESS, GetDebugInterface, ID3d12DebugVtbl, ID3d12DeviceVtbl,
    ID3d12GraphicsCommandListVtbl, ID3d12InfoQueueVtbl, IID_ID3D12_DEBUG, IID_ID3D12_INFO_QUEUE,
    IID_ID3D12_RESOURCE,
};

use super::{
    Buffer, DescriptorHeap, ONE_SAMPLE, RawEntry, SoftwareGpuError, buffer, d3d12_entry,
    descriptor_heap, device, execute, made, resource,
};
use crate::gpu_timer::com::{self, Owned, vtbl};
use crate::pass_draws::{Draw, Indices, Pass, Vertices};
use crate::visible_triangles::{Card, Place, Room, Shaders, Totals, Values};

/// The number of the depth's entry in the table of textures.
pub const DEPTH_TEXTURE: u32 = 1;

/// The bytes of one of the game's commands.
const COMMAND: usize = 32;

/// A frame, each part in the bytes the game has it in.
#[derive(Clone, Debug)]
pub struct Scene<'a> {
    pub frame: &'a [u8],
    pub pass: &'a [u8],
    /// The picture the passes draw into.
    pub picture: [u32; 2],
    /// The size of the depth the frame's values name.
    pub size_named: [u32; 2],
    /// What the depth passes have drawn once the second look is taken, as
    /// large as the picture.
    pub so_far: &'a [f32],
    pub things: &'a [u8],
    /// The list all draws take their things from.
    pub list: &'a [u8],
    pub models: &'a [Model],
}

/// A model and the commands that draw it in a depth pass and in the main one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub vertices: Vec<u8>,
    pub stride: u32,
    pub indices: Vec<u16>,
    pub in_depth: [u32; 8],
    pub in_main: [u32; 8],
}

/// A command of the check's own, with the corners it draws.
pub type OwnCommand = ([u32; 8], Vec<u16>);

/// What the check leaves of a model's draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    /// What the guess has the depth pass draw, and what the second look adds.
    pub guessed: Vec<OwnCommand>,
    pub added: Vec<OwnCommand>,
    /// How many times the game's own draw comes after them.
    pub whole: u32,
    /// What the main pass draws, and how many times the game's own comes
    /// after that.
    pub main: Vec<OwnCommand>,
    pub main_whole: u32,
}

/// The check on the software graphics card.
pub struct Checker {
    device: Owned,
    queue: Owned,
    card: Card,
    room: Room,
    /// The models of the frame before. One that comes again lies where it
    /// did, as in the game.
    models: Vec<Held>,
}

/// A model that lies on the card, its corners and its indices.
#[derive(Clone)]
struct Held {
    model: Model,
    buffers: Rc<[Buffer; 2]>,
}

impl Held {
    /// Whether it is this one, whatever draws it.
    fn is(&self, other: &Model) -> bool {
        let parts = |model: &Model| (model.stride, model.vertices.len());
        parts(&self.model) == parts(other)
            && self.model.vertices == other.vertices
            && self.model.indices == other.indices
    }

    /// The draw of it whose command stands at this number and whose things
    /// stand in the list at this address. It says it has as many triangles as
    /// the check asks for, whatever the model has.
    fn draw(&self, list: u64, number: usize) -> Draw {
        let [vertices, indices] = &*self.buffers;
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
                stride: self.model.stride,
            },
            things: Vertices {
                at: list,
                bytes: 0,
                stride: 8,
            },
            at: (number * COMMAND) as u64,
            most: 1,
        }
    }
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
            room,
            models: Vec::new(),
        })
    }

    /// Runs the check of one frame. Answers what it leaves of each model's
    /// draws, and the totals of an earlier frame, once they are there.
    pub fn run(&mut self, scene: &Scene) -> Result<(Vec<Left>, Option<Totals>), SoftwareGpuError> {
        let failed = SoftwareGpuError::Failed;
        let buffer = |bytes: &[u8]| buffer(&self.device, bytes, bytes.len());
        let (frame_values, pass_values) = (buffer(scene.frame)?, buffer(scene.pass)?);
        let (things, list) = (buffer(scene.things)?, buffer(scene.list)?);
        // only its size is asked for, so nothing is written into it
        let named = described(scene.size_named, DXGI_FORMAT_R32_FLOAT, 0);
        let named = resource(&self.device, &named)?;
        let so_far = self.depth(scene.picture, scene.so_far)?;
        let heap = self.heap(&things, &named)?;
        let commands: Vec<u8> = scene
            .models
            .iter()
            .map(|model| model.in_depth)
            .chain(scene.models.iter().map(|model| model.in_main))
            .flatten()
            .flat_map(u32::to_le_bytes)
            .collect();
        let commands = buffer(&commands)?;
        let (frame, totals) = self
            .card
            .open(scene.picture, so_far.as_ptr())
            .ok_or(failed("opening a frame"))?;

        let mut models: Vec<Held> = Vec::new();
        for model in scene.models {
            let mut held = models.iter().chain(&self.models);
            let own = match held.find(|held| held.is(model)) {
                Some(held) => held.clone(),
                None => self.hold(model)?,
            };
            models.push(own);
        }
        let take = |is_depth: bool| {
            let first = if is_depth { 0 } else { models.len() };
            let own = models.iter().zip(first..);
            own.map(|(held, number)| {
                let draw = held.draw(list.address, number);
                frame.take(&draw, commands.object.as_ptr(), is_depth)
            })
            .collect::<Vec<Option<Place>>>()
        };
        let places: Vec<_> = take(true).into_iter().zip(take(false)).collect();
        let values = Values {
            frame: frame_values.address,
            pass: pass_values.address,
            things: heap.gpu_start,
            textures: heap.gpu_start,
            heap: heap.object.as_ptr(),
        };
        let recorded = self.card.record(&frame, &values);
        let lists = recorded.map_err(|error| {
            SoftwareGpuError::Wrong(self.complaint().unwrap_or_else(|| error.to_string()))
        })?;
        if let Some(lists) = lists {
            // in one call, as the game's own go with them
            let mut all = vec![lists.guess];
            all.extend(lists.look);
            all.push(lists.carry);
            execute(&self.device, &self.queue, &all)?;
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

    /// The corners and the indices of a model on the card.
    fn hold(&self, model: &Model) -> Result<Held, SoftwareGpuError> {
        let buffer = |bytes: &[u8]| buffer(&self.device, bytes, bytes.len());
        let indices: Vec<u8> = model
            .indices
            .iter()
            .flat_map(|index| index.to_le_bytes())
            .collect();
        let buffers = [buffer(&model.vertices)?, buffer(&indices)?];
        Ok(Held {
            model: model.clone(),
            buffers: Rc::new(buffers),
        })
    }

    /// A depth a pass draws into, filled and in the state such a pass leaves
    /// it in.
    fn depth(&self, size: [u32; 2], texels: &[f32]) -> Result<Owned, SoftwareGpuError> {
        let [width, height] = size;
        let heap = D3d12HeapProperties {
            kind: D3D12_HEAP_TYPE_DEFAULT,
            ..D3d12HeapProperties::default()
        };
        let desc = described(
            size,
            DXGI_FORMAT_R32_TYPELESS,
            D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL,
        );
        let mut out = ptr::null_mut();
        // SAFETY: the device is a live ID3D12Device.
        let table = unsafe { vtbl::<ID3d12DeviceVtbl>(self.device.as_ptr()) };
        // SAFETY: the heap properties, the description, the id and the out pointer outlive the call, and no clear value is given.
        let result = unsafe {
            (table.create_committed_resource)(
                self.device.as_ptr(),
                &raw const heap,
                0,
                &raw const desc,
                D3D12_RESOURCE_STATE_COPY_DEST,
                ptr::null(),
                &IID_ID3D12_RESOURCE,
                &raw mut out,
            )
        };
        let object = made("CreateCommittedResource", result, out)?;
        let pitch = (width * 4).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
        let mut rows = Vec::new();
        for row in texels.chunks(width as usize) {
            rows.extend(row.iter().flat_map(|texel| texel.to_le_bytes()));
            rows.resize(rows.len().next_multiple_of(pitch as usize), 0);
        }
        let rows = buffer(&self.device, &rows, rows.len())?;
        let from = D3d12TextureCopyLocation {
            resource: rows.object.as_ptr(),
            kind: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            place: D3d12CopyPlace {
                footprint: D3d12PlacedFootprint {
                    offset: 0,
                    format: DXGI_FORMAT_R32_FLOAT,
                    width,
                    height,
                    depth: 1,
                    row_pitch: pitch,
                },
            },
        };
        let to = D3d12TextureCopyLocation {
            resource: object.as_ptr(),
            kind: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            place: D3d12CopyPlace { subresource: 0 },
        };
        let written = D3d12TransitionBarrier {
            kind: 0,
            flags: 0,
            resource: object.as_ptr(),
            subresource: 0,
            before: D3D12_RESOURCE_STATE_COPY_DEST,
            after: D3D12_RESOURCE_STATE_DEPTH_WRITE,
        };
        self.run_once(|list, table| {
            // SAFETY: both places outlive the call, and the buffer holds every row of the texture.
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
            // SAFETY: a plain transition of a live texture out of the state it is in.
            unsafe { (table.resource_barrier)(list, 1, &raw const written) };
        })?;
        Ok(object)
    }

    /// Records a list, runs it and waits for its end.
    fn run_once(
        &self,
        record: impl FnOnce(*mut c_void, &ID3d12GraphicsCommandListVtbl),
    ) -> Result<(), SoftwareGpuError> {
        let recorded = recorded(&self.device, record)?;
        execute(&self.device, &self.queue, &[recorded.list.as_ptr()])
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
    fn read(
        &self,
        places: &[(Option<Place>, Option<Place>)],
    ) -> Result<Vec<Left>, SoftwareGpuError> {
        let mut copies = Vec::new();
        for (from, bytes) in self.card.lists() {
            let length = usize::try_from(bytes).unwrap_or(usize::MAX);
            copies.push((from, bytes, buffer(&self.device, &[], length)?));
        }
        self.run_once(|list, table| {
            for (from, bytes, to) in &copies {
                // SAFETY: both buffers are live and hold this many bytes.
                unsafe {
                    (table.copy_buffer_region)(list, to.object.as_ptr(), 0, *from, 0, *bytes);
                }
            }
        })?;
        let lists: Vec<Vec<u8>> = copies.iter().map(|(_, _, copy)| copy.bytes()).collect();
        let [corners, drawn, counts] = lists.as_slice() else {
            return Err(SoftwareGpuError::Failed("reading the lists"));
        };
        let lists = ReadLists {
            corners: corners
                .as_chunks()
                .0
                .iter()
                .map(|&bytes| u16::from_le_bytes(bytes))
                .collect(),
            drawn: words(drawn),
            counts: words(counts),
        };
        let left = places.iter().map(|(depth, main)| {
            // where the check took no draw the game's own was never replaced
            let (mut guessed, mut added, mut whole) = (Vec::new(), Vec::new(), 1);
            if let Some(place) = depth {
                let [first, second, own] = Room::depth_counts(place.number);
                guessed = lists.commands(place.first, first)?;
                added = lists.commands(place.first_look(), second)?;
                whole = lists.count(own)?;
            }
            let (mut in_main, mut main_whole) = (Vec::new(), 1);
            if let Some(place) = main {
                let [first, own] = self.room.main_counts(place.number);
                in_main = lists.commands(place.first, first)?;
                main_whole = lists.count(own)?;
            }
            Some(Left {
                guessed,
                added,
                whole,
                main: in_main,
                main_whole,
            })
        });
        left.collect::<Option<Vec<_>>>()
            .ok_or(SoftwareGpuError::Failed("reading a draw's commands"))
    }

    fn complaint(&self) -> Option<String> {
        complaint(&self.device)
    }
}

/// A list that is closed, with the memory it was recorded into.
pub(crate) struct Recorded {
    pub(crate) list: Owned,
    _allocator: Owned,
}

/// Records a list and closes it.
pub(crate) fn recorded(
    device: &Owned,
    record: impl FnOnce(*mut c_void, &ID3d12GraphicsCommandListVtbl),
) -> Result<Recorded, SoftwareGpuError> {
    let failed = SoftwareGpuError::Failed;
    let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
    let allocator =
        com::create_allocator(device.as_ptr(), kind).ok_or(failed("CreateCommandAllocator"))?;
    let list = com::create_list(device.as_ptr(), kind, allocator.as_ptr())
        .ok_or(failed("CreateCommandList"))?;
    if !com::reopen(list.as_ptr(), allocator.as_ptr()) {
        return Err(failed("Reset"));
    }
    // SAFETY: the list is a live ID3D12GraphicsCommandList.
    record(list.as_ptr(), unsafe {
        vtbl::<ID3d12GraphicsCommandListVtbl>(list.as_ptr())
    });
    if !com::close(list.as_ptr()) {
        return Err(failed("Close"));
    }
    Ok(Recorded {
        list,
        _allocator: allocator,
    })
}

/// The first wrong call Direct3D's own checks found, where they run.
pub(crate) fn complaint(device: &Owned) -> Option<String> {
    let queue = com::query(device.as_ptr(), &IID_ID3D12_INFO_QUEUE)?;
    // SAFETY: the object is a live ID3D12InfoQueue.
    let table = unsafe { vtbl::<ID3d12InfoQueueVtbl>(queue.as_ptr()) };
    // SAFETY: the call only counts the messages.
    let count = unsafe { (table.get_count)(queue.as_ptr()) };
    (0..count).find_map(|index| {
        let mut length = 0;
        // SAFETY: with no place for the message the call only answers its length.
        let result =
            unsafe { (table.get_message)(queue.as_ptr(), index, ptr::null_mut(), &raw mut length) };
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

/// The check's lists as the processor reads them.
struct ReadLists {
    corners: Vec<u16>,
    drawn: Vec<u32>,
    counts: Vec<u32>,
}

impl ReadLists {
    /// The count that stands so many bytes into the counts.
    fn count(&self, at: u64) -> Option<u32> {
        self.counts.get(usize::try_from(at / 4).ok()?).copied()
    }

    /// The commands from this one on, as many as are counted at that place.
    fn commands(&self, first: u32, count_at: u64) -> Option<Vec<OwnCommand>> {
        let count = self.count(count_at)? as usize;
        let own = self.drawn.get(first as usize * COMMAND / 4..)?;
        own.as_chunks::<8>()
            .0
            .iter()
            .take(count)
            .map(|command| {
                let [_, _, count, _, first, ..] = command.map(|word| word as usize);
                let corners = if count == 0 {
                    // one that had no room draws nothing from wherever it says
                    Vec::new()
                } else {
                    self.corners.get(first..first + count)?.to_vec()
                };
                Some((*command, corners))
            })
            .collect()
    }
}

/// A texture of one level, of this size and format.
fn described([width, height]: [u32; 2], format: u32, flags: u32) -> D3d12ResourceDesc {
    D3d12ResourceDesc {
        dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        width: u64::from(width),
        height,
        depth_or_array_size: 1,
        mip_levels: 1,
        format,
        sample_desc: ONE_SAMPLE,
        layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        flags,
        ..D3d12ResourceDesc::default()
    }
}

/// The words of a list.
fn words(bytes: &[u8]) -> Vec<u32> {
    let chunks = bytes.as_chunks().0.iter();
    chunks.map(|&bytes| u32::from_le_bytes(bytes)).collect()
}

/// Has Direct3D check every call of the devices made from here on, where
/// Windows has its optional part for that.
pub(crate) fn check_calls() {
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
