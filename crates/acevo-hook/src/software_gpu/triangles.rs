//! Runs the check of single triangles as the mod does, with its own lists and
//! its own recording, on a frame a test makes up. Where Windows has
//! Direct3D's own checks, a wrong call fails the run.

use std::ffi::{CStr, c_void};
use std::ptr;
use std::rc::Rc;

use acevo_sys::d3d12::{
    D3D12_BUFFER_SRV_FLAG_RAW, D3D12_COMMAND_LIST_TYPE_DIRECT,
    D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING, D3D12_HEAP_TYPE_DEFAULT,
    D3D12_MESSAGE_SEVERITY_ERROR, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL, D3D12_RESOURCE_STATE_COPY_DEST,
    D3D12_RESOURCE_STATE_DEPTH_WRITE, D3D12_SRV_DIMENSION_BUFFER,
    D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
    D3D12_TEXTURE_DATA_PITCH_ALIGNMENT, D3D12_TEXTURE_LAYOUT_UNKNOWN, D3d12BufferViewDesc,
    D3d12ConstantBufferViewDesc, D3d12CopyPlace, D3d12HeapProperties, D3d12Message,
    D3d12PlacedFootprint, D3d12ResourceDesc, D3d12TextureCopyLocation, D3d12TransitionBarrier,
    DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32_TYPELESS, DxgiSampleDesc, GetDebugInterface,
    ID3d12DebugVtbl, ID3d12DeviceVtbl, ID3d12GraphicsCommandListVtbl, ID3d12InfoQueueVtbl,
    IID_ID3D12_DEBUG, IID_ID3D12_INFO_QUEUE, IID_ID3D12_RESOURCE,
};
use acevo_sys::game::layout::MATERIAL_WIND;

use super::samples::Filling;
use super::{Buffer, RawEntry, SoftwareGpuError, buffer, d3d12_entry, device, execute, made};
use crate::gpu_timer::com::{self, Heap, Owned, vtbl};
use crate::model_lists;
use crate::pass_draws::{Asked, Draw, Indices, One, Pass, Vertices};
use crate::visible_triangles::{Card, In, Place, Room, Shaders, Tables, Totals, Values, View};

/// The bytes of one of the game's commands.
const COMMAND: usize = 32;

/// Which pass a draw is in means nothing here.
const PASS: Pass = Pass {
    kind: 10,
    picture: [0; 4],
};

/// A frame, each part in the bytes the game has it in.
#[derive(Clone, Debug)]
pub struct Scene<'a> {
    pub frame: &'a [u8],
    pub pass: &'a [u8],
    /// The size of the depth the passes draw into, and the samples a pixel.
    pub depth: [u32; 2],
    pub samples: u32,
    /// The part of it that is the view's, left, top, right and bottom, and
    /// whether that is one half for each eye.
    pub part: [i32; 4],
    pub both_eyes: bool,
    /// What the depth passes have drawn once the second look is taken, all of
    /// the depth row by row, the samples of a pixel one after the other.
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
    /// The numbers of its corners, and whether they have 32 bits on the card.
    pub indices: Vec<u32>,
    pub wide: bool,
    pub in_depth: [u32; 8],
    pub in_main: [u32; 8],
    /// Whether it stands once, so the game draws it by the numbers in those
    /// commands and has no command of the card's. Its own values then start
    /// with its place.
    pub alone: bool,
    /// Whether its pixels take their samples by the number of a triangle.
    pub by_number: bool,
    /// The model's own values, whose address each command starts with. A test
    /// marks the two words there, and finds its marks in the check's commands
    /// where these have the address.
    pub values: Vec<u8>,
    /// What the wind does to its material, where the game's program for it
    /// bends it.
    pub wind: Option<Vec<u8>>,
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
    /// What puts boxes behind the list of a model, if anything does.
    boxes: Option<Around>,
    /// The models of the frame before. One that comes again lies where it
    /// did, as in the game.
    models: Vec<Held>,
}

/// The boxes of a model, or none.
type Around = Box<dyn Fn(&model_lists::Model<u32>) -> Option<Vec<model_lists::Around>>>;

/// A model that lies on the card, its corners and its indices, and how far
/// behind the start of those its boxes start.
#[derive(Clone)]
struct Held {
    model: Model,
    buffers: Rc<[Buffer; 2]>,
    boxes: Option<u32>,
}

impl Held {
    /// Whether it is this one, whatever draws it.
    fn is(&self, other: &Model) -> bool {
        let parts = |model: &Model| (model.stride, model.vertices.len());
        parts(&self.model) == parts(other)
            && self.model.vertices == other.vertices
            && self.model.indices == other.indices
            && self.model.wide == other.wide
    }

    /// The draw of it by the game's own numbers, with its values here.
    fn one(&self, [_, _, corners, times, first, base, first_time, _]: [u32; 8], at: u64) -> One {
        let [vertices, indices] = &*self.buffers;
        One {
            pass: PASS,
            indices: Indices {
                at: indices.address,
                bytes: 0,
                format: if self.model.wide { 42 } else { 57 },
            },
            model: Vertices {
                at: vertices.address,
                bytes: 0,
                stride: self.model.stride,
            },
            asked: Asked {
                corners,
                times,
                first,
                base: base.cast_signed(),
                first_time,
            },
            values: at,
            by_number: self.model.by_number,
        }
    }

    /// The draw of it whose command stands at this number, whose things stand
    /// in the list at this address and whose material has this table. It says
    /// it has as many triangles as the check asks for, whatever the model has.
    fn draw(&self, list: u64, number: usize, wind: Option<u64>) -> Draw {
        let [vertices, indices] = &*self.buffers;
        Draw {
            pass: PASS,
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
            by_number: self.model.by_number,
            wind,
        }
    }
}

/// The own values of all models one behind the other, as the game has them in
/// one buffer, and how far in there each has its own, once for either pass.
fn all_values(models: &[Model]) -> (Vec<u8>, Vec<[usize; 2]>) {
    let mut all = Vec::new();
    let mut put = |values: &[u8]| {
        let start = all.len();
        all.extend_from_slice(values);
        // a shader takes them from every 256th byte on
        all.resize(all.len().next_multiple_of(256), 0);
        start
    };
    let starts = models
        .iter()
        .map(|model| [(); 2].map(|()| put(&model.values)));
    let starts = starts.collect();
    (all, starts)
}

/// The commands of all models, the depth pass's and then the main one's, with
/// the address of the model's values where the test has its marks. Each has
/// the values once for either pass.
fn commands(models: &[Model], values: &[[u64; 2]]) -> Vec<u8> {
    let with = |[_, _, rest @ ..]: [u32; 8], values: &u64| {
        let address = values.to_le_bytes();
        let rest = rest.map(u32::to_le_bytes);
        [address.as_slice(), rest.as_flattened()].concat()
    };
    let own = || models.iter().zip(values);
    let depth = own().flat_map(|(model, [values, _])| with(model.in_depth, values));
    let main = own().flat_map(|(model, [_, values])| with(model.in_main, values));
    depth.chain(main).collect()
}

/// Puts the marks of the game's command back into the ones of the check's own
/// that have the address of these values.
fn mark(commands: &mut [OwnCommand], values: u64, [first, second, ..]: [u32; 8]) {
    for ([low, high, ..], _) in commands {
        if u64::from(*low) | u64::from(*high) << 32 == values {
            (*low, *high) = (first, second);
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
            boxes: None,
            models: Vec::new(),
        })
    }

    /// The same with the boxes this puts around the triangles of each model.
    #[must_use]
    pub fn with_boxes(
        self,
        around: impl Fn(&model_lists::Model<u32>) -> Option<Vec<model_lists::Around>> + 'static,
    ) -> Checker {
        Checker {
            boxes: Some(Box::new(around)),
            ..self
        }
    }

    /// Runs the check of one frame. Answers what it leaves of each model's
    /// draws, and the totals of an earlier frame, once they are there.
    pub fn run(&mut self, scene: &Scene) -> Result<(Vec<Left>, Option<Totals>), SoftwareGpuError> {
        let failed = SoftwareGpuError::Failed;
        let buffer = |bytes: &[u8]| buffer(&self.device, bytes, bytes.len());
        let (frame_values, pass_values) = (buffer(scene.frame)?, buffer(scene.pass)?);
        let (things, list) = (buffer(scene.things)?, buffer(scene.list)?);
        let so_far = self.depth(scene)?;
        let view = com::description(so_far.as_ptr());
        let view = View::of(&view, scene.part, 0, scene.both_eyes)
            .map_err(|rest| SoftwareGpuError::Wrong(format!("the check rests, {rest:?}")))?;
        let winds = scene.models.iter().map(|model| model.wind.as_deref());
        let winds = winds
            .map(|wind| wind.map(buffer).transpose())
            .collect::<Result<Vec<Option<Buffer>>, _>>()?;
        let (heap, materials) = self.heap(&things, &winds)?;
        let tables = Tables {
            start: heap.gpu_start,
            step: u64::from(heap.step),
        };
        let (all_values, starts) = all_values(scene.models);
        let all_values = buffer(&all_values)?;
        let address = |start: usize| all_values.address + start as u64;
        let own_values: Vec<[u64; 2]> = starts.iter().map(|starts| starts.map(address)).collect();
        let commands = buffer(&commands(scene.models, &own_values))?;
        let (frame, totals) = self
            .card
            .open(view, so_far.as_ptr(), tables)
            .ok_or(failed("opening a frame"))?;

        let mut models: Vec<Held> = Vec::new();
        for model in scene.models {
            let mut held = models.iter().chain(&self.models);
            let own = match held.find(|held| held.is(model)) {
                Some(held) => Held {
                    model: model.clone(),
                    buffers: Rc::clone(&held.buffers),
                    boxes: held.boxes,
                },
                None => self.hold(model)?,
            };
            models.push(own);
        }
        let take = |is_depth: bool| {
            let first = if is_depth { 0 } else { models.len() };
            let own = models.iter().zip(first..).zip(&materials).zip(&own_values);
            own.map(|(((held, number), &wind), &[in_depth, in_main])| {
                let pass = if is_depth {
                    In::Depth(held.boxes)
                } else {
                    In::Main
                };
                if held.model.alone {
                    let (asked, values) = if is_depth {
                        (held.model.in_depth, in_depth)
                    } else {
                        (held.model.in_main, in_main)
                    };
                    return frame.take_alone(&held.one(asked, values), pass);
                }
                let draw = held.draw(list.address, number, wind);
                frame.take(&draw, commands.object.as_ptr(), pass)
            })
            .collect::<Vec<Option<Place>>>()
        };
        let places: Vec<_> = take(true).into_iter().zip(take(false)).collect();
        let values = Values {
            frame: frame_values.address,
            pass: pass_values.address,
            things: heap.gpu_start,
            heap: heap.object.as_ptr(),
            tables,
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
        // a wrong call may have cost the whole card, so what Direct3D says of it comes first
        let read = self.read(&places);
        let complained = |error| self.complaint().map_or(error, SoftwareGpuError::Wrong);
        let mut left = read.map_err(complained)?;
        for ((left, model), &[in_depth, in_main]) in
            left.iter_mut().zip(scene.models).zip(&own_values)
        {
            mark(&mut left.guessed, in_depth, model.in_depth);
            mark(&mut left.added, in_depth, model.in_depth);
            mark(&mut left.main, in_main, model.in_main);
        }
        self.models = models;
        match self.complaint() {
            Some(complaint) => Err(SoftwareGpuError::Wrong(complaint)),
            None => Ok((left, totals)),
        }
    }

    /// The corners and the indices of a model on the card, its boxes behind
    /// those.
    fn hold(&self, model: &Model) -> Result<Held, SoftwareGpuError> {
        let buffer = |bytes: &[u8]| buffer(&self.device, bytes, bytes.len());
        // the lower half stands first
        let length = if model.wide { 4 } else { 2 };
        let numbers = model.indices.iter().map(|index| index.to_le_bytes());
        let mut indices: Vec<u8> = numbers
            .flat_map(|bytes| bytes.into_iter().take(length))
            .collect();
        let own = model_lists::Model {
            list: &model.indices[..],
            corners: &model.vertices,
            corner_bytes: model.stride as usize,
            outline: &[],
        };
        let boxes = self.boxes.as_ref().and_then(|around| around(&own));
        let boxes = boxes.map(|boxes| {
            indices.resize(indices.len().next_multiple_of(4), 0);
            let at = indices.len();
            let numbers = boxes.as_flattened().as_flattened();
            indices.extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
            u32::try_from(at).unwrap_or(u32::MAX)
        });
        let buffers = [buffer(&model.vertices)?, buffer(&indices)?];
        Ok(Held {
            model: model.clone(),
            buffers: Rc::new(buffers),
            boxes,
        })
    }

    /// A depth a pass draws into, filled and in the state such a pass leaves
    /// it in.
    fn depth(&self, scene: &Scene) -> Result<Owned, SoftwareGpuError> {
        let (size, samples, texels) = (scene.depth, scene.samples, scene.so_far);
        let [width, height] = size;
        let heap = D3d12HeapProperties {
            kind: D3D12_HEAP_TYPE_DEFAULT,
            ..D3d12HeapProperties::default()
        };
        let desc = D3d12ResourceDesc {
            dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            width: u64::from(width),
            height,
            depth_or_array_size: 1,
            mip_levels: 1,
            format: DXGI_FORMAT_R32_TYPELESS,
            sample_desc: DxgiSampleDesc {
                count: samples,
                quality: 0,
            },
            layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            flags: D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL,
            ..D3d12ResourceDesc::default()
        };
        // one with several samples can only be drawn into
        let state = if samples > 1 {
            D3D12_RESOURCE_STATE_DEPTH_WRITE
        } else {
            D3D12_RESOURCE_STATE_COPY_DEST
        };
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
                state,
                ptr::null(),
                &IID_ID3D12_RESOURCE,
                &raw mut out,
            )
        };
        let object = made("CreateCommittedResource", result, out)?;
        if samples > 1 {
            let filling = Filling::new(&self.device, &object, (size, samples), texels)?;
            self.run_once(|list, table| filling.record(list, table))?;
            return Ok(object);
        }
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
        let failed = SoftwareGpuError::Failed;
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let allocator = com::create_allocator(self.device.as_ptr(), kind)
            .ok_or(failed("CreateCommandAllocator"))?;
        let list = com::create_list(self.device.as_ptr(), kind, allocator.as_ptr())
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
        execute(&self.device, &self.queue, &[list.as_ptr()])
    }

    /// A heap with the things' places and a table for the material of each
    /// model that has a wind, and the card's addresses of those.
    fn heap(
        &self,
        things: &Buffer,
        winds: &[Option<Buffer>],
    ) -> Result<(Heap, Vec<Option<u64>>), SoftwareGpuError> {
        let table_of = MATERIAL_WIND + 1;
        let count = u32::try_from(winds.len()).unwrap_or(u32::MAX);
        let heap = com::create_shader_heap(self.device.as_ptr(), 1 + count * table_of)
            .ok_or(SoftwareGpuError::Failed("CreateDescriptorHeap"))?;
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
        // SAFETY: the buffer is live and holds this many words, and the place is the heap's own.
        unsafe {
            (table.create_shader_resource_view)(
                self.device.as_ptr(),
                things.object.as_ptr(),
                (&raw const raw).cast(),
                heap.cpu_start,
            );
        }
        let materials = winds.iter().zip((1_u32..).step_by(table_of as usize));
        let materials = materials.map(|(wind, first)| {
            let desc = D3d12ConstantBufferViewDesc {
                at: wind.as_ref()?.address,
                bytes: 256,
            };
            let place = heap.cpu_start + (first + MATERIAL_WIND) as usize * heap.step as usize;
            // SAFETY: the description names a live buffer of 256 bytes, and the place is the heap's own.
            unsafe {
                (table.create_constant_buffer_view)(self.device.as_ptr(), &raw const desc, place);
            }
            Some(heap.gpu_start + u64::from(first) * u64::from(heap.step))
        });
        let materials = materials.collect();
        Ok((heap, materials))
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

/// The words of a list.
fn words(bytes: &[u8]) -> Vec<u32> {
    let chunks = bytes.as_chunks().0.iter();
    chunks.map(|&bytes| u32::from_le_bytes(bytes)).collect()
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
