//! The check's own lists on the graphics card, the work that fills them and
//! the draws that read them. All of a frame's numbers come from the addresses
//! the game draws with, so nothing here can be out of step with its corners.

use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::Arc;
use std::sync::atomic::{AtomicPtr, AtomicU64, Ordering};

use acevo_sys::d3d12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_INDIRECT_ARGUMENT_TYPE_CONSTANT,
    D3D12_INDIRECT_ARGUMENT_TYPE_DISPATCH, D3D12_INDIRECT_ARGUMENT_TYPE_SHADER_RESOURCE_VIEW,
    D3D12_RESOURCE_BARRIER_TYPE_UAV, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST,
    D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_INDEX_BUFFER,
    D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT, D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
    D3d12IndexBufferView, D3d12IndirectArgumentDesc, D3d12TransitionBarrier, DXGI_FORMAT_R16_UINT,
    ID3d12GraphicsCommandListVtbl,
};

use super::needs::Needs;
use super::plan::{
    COMMAND_BYTES, COUNT_BYTES, Entry, Levels, Place, Room, Shares, TOTALS_BYTES, Totals, asked,
    count_bytes, entry, is_checked, packed,
};
use crate::gpu_timer::com::{self, Owned, vtbl};
use crate::pass_draws::{Call, Draw};

/// How many frames' checks may be with the card or on their way at once.
const SLOTS: usize = 4;

/// The threads of a group that goes over the draws.
const DRAW_GROUP: u32 = 64;

/// The bytes the shaders keep for each draw that has work.
const WORK_BYTES: u32 = 40;

/// Every resource of a barrier's.
const ALL_OF_IT: u32 = u32::MAX;

/// Where the root signature in `check.hlsl` has each thing.
const CONSTANTS: u32 = 0;
const FRAME_VALUES: u32 = 1;
const PASS_VALUES: u32 = 2;
const DRAWS: u32 = 3;
const COMMANDS: u32 = 4;
/// The corners, the indices and the list of things of one draw.
const OF_A_DRAW: [u32; 3] = [5, 6, 7];
const OUTPUTS: u32 = 8;
const THINGS: u32 = 13;
const TEXTURES: u32 = 14;

/// The check's compiled shaders, one of them with the root signature all
/// share.
#[derive(Clone, Copy, Debug)]
pub struct Shaders {
    /// Makes the levels of the depth.
    pub levels: &'static [u8],
    /// Asks for the work of each draw.
    pub prepare: &'static [u8],
    /// Looks at the triangles.
    pub check: &'static [u8],
    /// Sends back what had no room.
    pub settle: &'static [u8],
}

/// Which of the check's parts Direct3D did not make.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("Direct3D could not make {0}")]
pub struct CardError(&'static str);

/// What the game hands the card for a pass.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Values {
    /// The card's addresses of the frame's values and of the pass's.
    pub(crate) frame: u64,
    pub(crate) pass: u64,
    /// The tables with the places of the things and with all textures.
    pub(crate) things: u64,
    pub(crate) textures: u64,
    /// The heap both lie in, a live `ID3D12DescriptorHeap`.
    pub(crate) heap: *mut c_void,
}

// SAFETY: the heap is free threaded, and the rest are the card's own addresses.
unsafe impl Send for Values {}

/// Memory the processor writes and the card reads, for the entries of one
/// frame's draws.
struct Table {
    object: Owned,
    entries: NonNull<Entry>,
    count: u32,
}

impl Table {
    fn new(device: *mut c_void, count: u32) -> Option<Table> {
        let bytes = u64::from(count) * size_of::<Entry>() as u64;
        let object = com::create_upload(device, bytes)?;
        let entries = com::map(object.as_ptr(), 0)?.cast();
        Some(Table {
            object,
            entries,
            count,
        })
    }

    /// Writes the entry with this number, which nobody else writes in this
    /// frame.
    fn write(&self, number: u32, entry: Entry) {
        if number < self.count {
            // SAFETY: the number lies inside the mapping, as checked.
            let place = unsafe { self.entries.add(number as usize) };
            // SAFETY: the place is mapped for as long as the object lives, the card is done with it, and each number is given out once a frame.
            unsafe { place.write(entry) };
        }
    }
}

/// The check's part of one frame.
pub(crate) struct Frame {
    room: Room,
    table: Table,
    corners: D3d12IndexBufferView,
    drawn: Owned,
    counts: Owned,
    /// How much of the room is given out.
    shares: Shares,
    /// What each model needed lately, and the model of each draw.
    needs: Arc<Needs>,
    models: Box<[AtomicU64]>,
    /// The game's buffer of commands, which all draws of a pass share.
    commands: AtomicPtr<c_void>,
    picture: [u32; 2],
    /// The levels of the picture's depth and their memory, held until the
    /// card is done with the frame.
    levels: Option<(Levels, Owned)>,
}

// SAFETY: what it holds is free threaded, the mapped table belongs to the object beside it, and no more than one thread writes an entry of it, the one that was given its number.
unsafe impl Send for Frame {}
// SAFETY: as above.
unsafe impl Sync for Frame {}

impl Frame {
    /// Has the check look at the triangles of this draw, and records what
    /// draws the ones it keeps in the draw's place. Answers whether it did.
    pub(super) fn draw(&self, draw: &Draw, call: &Call) -> bool {
        let place = self.take(draw, call.commands);
        if let Some(place) = place {
            self.record(draw, call, place);
        }
        place.is_some()
    }

    /// Has the check look at the triangles of this draw, whose commands lie
    /// in this buffer. Answers its place in the lists, or none where it does
    /// not.
    pub(crate) fn take(&self, draw: &Draw, commands: *mut c_void) -> Option<Place> {
        if !is_checked(draw) || !self.is_from(commands) {
            return None;
        }
        let model = draw.indices.at;
        let place = self.shares.take(self.needs.share(model), self.room)?;
        self.table.write(place.number, entry(draw, place)?);
        let own = self.models.get(place.number as usize)?;
        own.store(model, Ordering::Release);
        Some(place)
    }

    /// Keeps in mind what each draw's model asked for, out of what the card
    /// counted.
    fn learn(&self, counted: &[u32]) {
        for (model, &asked) in self.models.iter().zip(asked(counted, self.draws())) {
            self.needs.learn(model.load(Ordering::Acquire), asked);
        }
    }

    /// Whether the draw's commands lie where those of the first one do.
    fn is_from(&self, commands: *mut c_void) -> bool {
        let none = ptr::null_mut();
        let first =
            self.commands
                .compare_exchange(none, commands, Ordering::AcqRel, Ordering::Acquire);
        first.map_or_else(|held| held == commands, |_| true)
    }

    /// Draws the triangles the check keeps, then the whole model, which the
    /// check turns off where it had room.
    fn record(&self, draw: &Draw, call: &Call, place: Place) {
        let game_s = D3d12IndexBufferView {
            at: draw.indices.at,
            bytes: draw.indices.bytes,
            format: draw.indices.format,
        };
        let count = u64::from(TOTALS_BYTES) + u64::from(place.number) * u64::from(COUNT_BYTES);
        let own = u64::from(place.first) * u64::from(COMMAND_BYTES);
        let list = Recorder::of(call.list);
        list.set_indices(&self.corners);
        list.execute(
            call.signature,
            place.commands,
            (self.drawn.as_ptr(), own),
            (self.counts.as_ptr(), count),
        );
        list.set_indices(&game_s);
        list.execute(
            call.signature,
            1,
            (call.commands, draw.at),
            (self.counts.as_ptr(), count + 4),
        );
    }

    /// How many draws have an entry.
    fn draws(&self) -> u32 {
        self.shares.draws(self.room)
    }
}

/// What a frame's check needs until the card is done with it.
struct Slot {
    frame: Arc<Frame>,
    allocator: Owned,
    /// What the card leaves counted, and where the processor reads that.
    counted: Owned,
    words: NonNull<u32>,
    count: usize,
    /// What the fence reads once the card is done, and whether what it
    /// counted is still to be read.
    done_at: u64,
    unread: bool,
}

// SAFETY: the mapped words belong to the object beside them, which is free threaded, and only the one who holds the card reads them.
unsafe impl Send for Slot {}

impl Slot {
    /// The totals of the frame before, once. What its draws asked for is kept
    /// in mind for the next ones. It is only called once the card is done
    /// with that frame.
    fn take_totals(&mut self) -> Option<Totals> {
        if !std::mem::take(&mut self.unread) {
            return None;
        }
        // SAFETY: the memory is mapped for as long as the object lives and holds this many words, and the card is done with it.
        let counted = unsafe { std::slice::from_raw_parts(self.words.as_ptr(), self.count) };
        self.frame.learn(counted);
        counted.first_chunk().copied().map(Totals::read)
    }
}

/// The pipelines and lists of the check on one graphics card.
pub(crate) struct Card {
    device: Owned,
    room: Room,
    signature: Owned,
    make_levels: Owned,
    prepare: Owned,
    check: Owned,
    settle: Owned,
    /// How the card reads the work of one draw.
    each: Owned,
    corners: Owned,
    drawn: Owned,
    counts: Owned,
    work: Owned,
    /// How many draws have work, which the count goes on past.
    found: Owned,
    levels: Option<(Levels, Owned)>,
    /// The one used longest ago first.
    slots: Vec<Slot>,
    list: Owned,
    fence: Owned,
    asked: u64,
}

impl Card {
    /// Makes all of it on this live device. The shaders are built here, which
    /// takes the driver a moment.
    pub(crate) fn on(device: Owned, shaders: &Shaders, room: Room) -> Result<Card, CardError> {
        let at = device.as_ptr();
        let signature = com::create_root_signature(at, shaders.check)
            .ok_or(CardError("the check's root signature"))?;
        let pipeline = |shader: &[u8], name| {
            com::create_compute_pipeline(at, signature.as_ptr(), shader).ok_or(CardError(name))
        };
        let buffer = |bytes: u64, name| com::create_card_buffer(at, bytes).ok_or(CardError(name));
        let make_levels = pipeline(shaders.levels, "the shader for the levels of the depth")?;
        let prepare = pipeline(shaders.prepare, "the shader that asks for the work")?;
        let check = pipeline(shaders.check, "the shader that looks at the triangles")?;
        let settle = pipeline(shaders.settle, "the shader that sends draws back")?;
        let each =
            work_signature(at, &signature).ok_or(CardError("the work's command signature"))?;
        let corners = buffer(room.corner_bytes(), "the list of corners")?;
        let drawn = buffer(room.command_bytes(), "the list of commands")?;
        let counts = buffer(room.count_bytes(), "the draws' counts")?;
        let work = buffer(
            u64::from(room.draws) * u64::from(WORK_BYTES),
            "the list of work",
        )?;
        let found = buffer(4, "the count of the work")?;
        let lists = (&corners, &drawn, &counts);
        let needs = Arc::new(Needs::new());
        let slots = (0..SLOTS)
            .map(|_| slot(at, room, lists, &needs))
            .collect::<Option<Vec<Slot>>>()
            .ok_or(CardError("the memory for the draws"))?;
        let list = slots
            .first()
            .and_then(|slot| {
                com::create_list(at, D3D12_COMMAND_LIST_TYPE_DIRECT, slot.allocator.as_ptr())
            })
            .ok_or(CardError("a command list"))?;
        // the name only helps whoever looks at a frame with a tool
        com::set_name(list.as_ptr(), "acevo visible triangles");
        let fence = com::create_fence(at).ok_or(CardError("a fence"))?;
        Ok(Card {
            device,
            room,
            signature,
            make_levels,
            prepare,
            check,
            settle,
            each,
            corners,
            drawn,
            counts,
            work,
            found,
            levels: None,
            slots,
            list,
            fence,
            asked: 0,
        })
    }

    /// Starts a frame whose main pass draws into a picture of this size, and
    /// answers the totals of the frame that had its place before. None where
    /// the card is behind, so the game draws this one itself.
    pub(crate) fn open(&mut self, picture: [u32; 2]) -> Option<(Arc<Frame>, Option<Totals>)> {
        let levels = self.levels_of(picture)?;
        let done = com::completed(self.fence.as_ptr());
        let number = self.slots.iter_mut().position(|slot| {
            // a frame somebody still holds is on its way
            slot.done_at <= done && Arc::get_mut(&mut slot.frame).is_some()
        })?;
        let mut slot = self.slots.remove(number);
        let totals = slot.take_totals();
        let started = Arc::get_mut(&mut slot.frame).map(|frame| {
            frame.shares = Shares::default();
            frame.commands = AtomicPtr::new(ptr::null_mut());
            frame.picture = picture;
            frame.levels = Some(levels);
        });
        let frame = Arc::clone(&slot.frame);
        self.slots.push(slot);
        started.map(|()| (frame, totals))
    }

    /// The levels for a picture of this size, made anew where the ones there
    /// are too small. A frame on its way keeps the old ones alive.
    fn levels_of(&mut self, picture: [u32; 2]) -> Option<(Levels, Owned)> {
        let levels = Levels::of(picture)?;
        if let Some((held, buffer)) = &self.levels
            && held.bytes() >= levels.bytes()
        {
            return Some((levels, buffer.clone()));
        }
        let buffer = com::create_card_buffer(self.device.as_ptr(), levels.bytes())?;
        self.levels = Some((levels, buffer.clone()));
        Some((levels, buffer))
    }

    /// The bytes it holds on the card, without the levels of the depth.
    pub(super) fn bytes(&self) -> u64 {
        let room = self.room;
        room.corner_bytes() + room.command_bytes() + room.count_bytes()
    }

    /// Records the check of the frame's draws. The list it answers has to go
    /// to the card right before the first one that holds such a draw. None
    /// where the frame has none.
    pub(crate) fn record(
        &mut self,
        frame: &Arc<Frame>,
        values: &Values,
    ) -> Result<Option<*mut c_void>, CardError> {
        if frame.draws() == 0 {
            return Ok(None);
        }
        let failed = CardError("the list of a frame's check");
        let own = |slot: &&Slot| Arc::ptr_eq(&slot.frame, frame);
        let slot = self.slots.iter().find(own).ok_or(failed)?;
        let (levels, buffer) = frame.levels.as_ref().ok_or(failed)?;
        let list = self.list.as_ptr();
        let opened = com::reset_allocator(slot.allocator.as_ptr())
            && com::reopen(list, slot.allocator.as_ptr());
        if !opened {
            return Err(failed);
        }
        self.record_into(
            Recorder::of(list),
            &Work {
                frame,
                values,
                commands: frame.commands.load(Ordering::Acquire),
                levels: *levels,
                levels_buffer: buffer.as_ptr(),
                counted: slot.counted.as_ptr(),
            },
        );
        if com::close(list) {
            Ok(Some(list))
        } else {
            Err(failed)
        }
    }

    fn record_into(&self, list: Recorder, work: &Work<'_>) {
        let draws = work.frame.draws();
        let constants = [1, draws, self.room.words, packed(work.frame.picture)];
        let table = com::gpu_address(work.frame.table.object.as_ptr());
        let outputs = [
            self.corners.as_ptr(),
            self.drawn.as_ptr(),
            self.counts.as_ptr(),
            self.work.as_ptr(),
            work.levels_buffer,
        ];
        // the game's culling wrote the commands and lists that are read here
        list.wait_for_writes();
        // a buffer goes back to the common state after each frame
        let common = (
            D3D12_RESOURCE_STATE_COMMON,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        );
        list.change(&outputs.map(|output| (output, common)));

        list.set_heap(work.values.heap);
        list.set_root(self.signature.as_ptr());
        list.set_constants(&constants);
        list.set_values(FRAME_VALUES, work.values.frame);
        list.set_values(PASS_VALUES, work.values.pass);
        list.set_input(DRAWS, table);
        list.set_input(COMMANDS, com::gpu_address(work.commands));
        for parameter in OF_A_DRAW {
            list.set_input(parameter, table);
        }
        for (parameter, output) in (OUTPUTS..).zip(outputs) {
            list.set_output(parameter, com::gpu_address(output));
        }
        list.set_table(THINGS, work.values.things);
        list.set_table(TEXTURES, work.values.textures);

        list.set_pipeline(&self.make_levels);
        for (level, [across, down]) in work.levels.groups() {
            list.set_constants(&[level]);
            list.dispatch(across, down);
            list.wait_for_writes();
        }
        list.set_pipeline(&self.prepare);
        list.dispatch(draws.div_ceil(DRAW_GROUP), 1);
        self.record_check(list, draws);

        // what the work set is gone after it, the first constant among them
        list.set_constants(&constants);
        list.set_pipeline(&self.settle);
        list.dispatch(draws.div_ceil(DRAW_GROUP), 1);
        self.record_end(list, work.counted, draws);
    }

    /// The work of all draws, whose number is copied aside first, since the
    /// buffer it stands in goes on being written.
    fn record_check(&self, list: Recorder, draws: u32) {
        let (counts, work, found) = (
            self.counts.as_ptr(),
            self.work.as_ptr(),
            self.found.as_ptr(),
        );
        let written = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        let copied = D3D12_RESOURCE_STATE_COPY_SOURCE;
        let asked = D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT;
        list.change(&[(work, (written, asked)), (counts, (written, copied))]);
        list.copy((found, 0), (counts, 4), 4);
        list.change(&[
            (counts, (copied, written)),
            (found, (D3D12_RESOURCE_STATE_COPY_DEST, asked)),
        ]);
        list.set_pipeline(&self.check);
        list.execute(self.each.as_ptr(), draws, (work, 0), (found, 0));
        list.wait_for_writes();
    }

    /// Hands the lists on to the game's draws and what was counted to the
    /// processor.
    fn record_end(&self, list: Recorder, counted: *mut c_void, draws: u32) {
        let counts = self.counts.as_ptr();
        let written = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        let copied = D3D12_RESOURCE_STATE_COPY_SOURCE;
        let asked = D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT;
        list.change(&[
            (
                self.corners.as_ptr(),
                (written, D3D12_RESOURCE_STATE_INDEX_BUFFER),
            ),
            (self.drawn.as_ptr(), (written, asked)),
            (counts, (written, copied)),
        ]);
        list.copy((counted, 0), (counts, 0), count_bytes(draws));
        list.change(&[(counts, (copied, asked))]);
    }

    /// The frame's check went to the card on this live queue, which is asked
    /// to say when it is done.
    pub(crate) fn sent(&mut self, frame: &Arc<Frame>, queue: *mut c_void) -> Result<(), CardError> {
        self.asked += 1;
        let own = |slot: &&mut Slot| Arc::ptr_eq(&slot.frame, frame);
        if let Some(slot) = self.slots.iter_mut().find(own) {
            slot.done_at = self.asked;
            slot.unread = true;
        }
        if com::signal(queue, self.fence.as_ptr(), self.asked) {
            Ok(())
        } else {
            Err(CardError("the mark at the end of a frame's check"))
        }
    }

    /// The lists of corners, of commands and of counts, for the tests.
    #[cfg(any(test, feature = "software-gpu"))]
    pub(crate) fn lists(&self) -> [(*mut c_void, u64); 3] {
        [
            (self.corners.as_ptr(), self.room.corner_bytes()),
            (self.drawn.as_ptr(), self.room.command_bytes()),
            (self.counts.as_ptr(), self.room.count_bytes()),
        ]
    }
}

/// What the recording of one frame's check needs of the frame.
struct Work<'a> {
    frame: &'a Frame,
    values: &'a Values,
    commands: *mut c_void,
    levels: Levels,
    levels_buffer: *mut c_void,
    counted: *mut c_void,
}

fn slot(
    device: *mut c_void,
    room: Room,
    (corners, drawn, counts): (&Owned, &Owned, &Owned),
    needs: &Arc<Needs>,
) -> Option<Slot> {
    let frame = Frame {
        room,
        table: Table::new(device, room.draws)?,
        corners: D3d12IndexBufferView {
            at: com::gpu_address(corners.as_ptr()),
            bytes: u32::try_from(room.corner_bytes()).ok()?,
            format: DXGI_FORMAT_R16_UINT,
        },
        drawn: drawn.clone(),
        counts: counts.clone(),
        shares: Shares::default(),
        needs: Arc::clone(needs),
        models: (0..room.draws).map(|_| AtomicU64::new(0)).collect(),
        commands: AtomicPtr::new(ptr::null_mut()),
        picture: [0; 2],
        levels: None,
    };
    let counted = com::create_readback(device, room.count_bytes())?;
    let bytes = usize::try_from(room.count_bytes()).ok()?;
    let words = com::map(counted.as_ptr(), bytes)?.cast();
    Some(Slot {
        frame: Arc::new(frame),
        allocator: com::create_allocator(device, D3D12_COMMAND_LIST_TYPE_DIRECT)?,
        counted,
        words,
        count: bytes / 4,
        done_at: 0,
        unread: false,
    })
}

/// A draw's work is its number, where its corners, indices and things lie,
/// and its groups. Direct3D takes the parameters in the order they stand in.
fn work_signature(device: *mut c_void, root: &Owned) -> Option<Owned> {
    let view = |parameter| D3d12IndirectArgumentDesc {
        kind: D3D12_INDIRECT_ARGUMENT_TYPE_SHADER_RESOURCE_VIEW,
        parameter,
        ..D3d12IndirectArgumentDesc::default()
    };
    let [vertices, indices, things] = OF_A_DRAW.map(view);
    let arguments = [
        D3d12IndirectArgumentDesc {
            kind: D3D12_INDIRECT_ARGUMENT_TYPE_CONSTANT,
            parameter: CONSTANTS,
            place: 0,
            count: 1,
        },
        vertices,
        indices,
        things,
        D3d12IndirectArgumentDesc {
            kind: D3D12_INDIRECT_ARGUMENT_TYPE_DISPATCH,
            ..D3d12IndirectArgumentDesc::default()
        },
    ];
    com::create_command_signature(device, root.as_ptr(), WORK_BYTES, &arguments)
}

/// A live `ID3D12GraphicsCommandList` that is open for recording, the
/// check's own or the one the game is recording on this thread. Every object
/// and address handed to it has to live until the card is done with the list.
#[derive(Clone, Copy)]
struct Recorder {
    list: *mut c_void,
    table: &'static ID3d12GraphicsCommandListVtbl,
}

impl Recorder {
    fn of(list: *mut c_void) -> Recorder {
        // SAFETY: the list is a live ID3D12GraphicsCommandList, as whoever hands it over says.
        let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
        Recorder { list, table }
    }

    fn set_heap(self, heap: *mut c_void) {
        // SAFETY: one live heap a shader may see, in an array that outlives the call.
        unsafe { (self.table.set_descriptor_heaps)(self.list, 1, &raw const heap) };
    }

    fn set_root(self, root: *mut c_void) {
        // SAFETY: the root signature is live.
        unsafe { (self.table.set_compute_root_signature)(self.list, root) };
    }

    fn set_pipeline(self, pipeline: &Owned) {
        // SAFETY: the pipeline is live and made with the root signature set before.
        unsafe { (self.table.set_pipeline_state)(self.list, pipeline.as_ptr()) };
    }

    /// Sets the first of the four constants.
    fn set_constants(self, values: &[u32]) {
        let count = u32::try_from(values.len()).unwrap_or_default();
        // SAFETY: the parameter has room for four constants, more than are ever set, and they outlive the call.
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

    fn set_values(self, parameter: u32, at: u64) {
        // SAFETY: the parameter is a constant buffer's in the root signature set before.
        unsafe { (self.table.set_compute_root_constant_buffer_view)(self.list, parameter, at) };
    }

    fn set_input(self, parameter: u32, at: u64) {
        // SAFETY: the parameter is an input's in the root signature set before.
        unsafe { (self.table.set_compute_root_shader_resource_view)(self.list, parameter, at) };
    }

    fn set_output(self, parameter: u32, at: u64) {
        // SAFETY: the parameter is an output's in the root signature set before.
        unsafe { (self.table.set_compute_root_unordered_access_view)(self.list, parameter, at) };
    }

    fn set_table(self, parameter: u32, at: u64) {
        // SAFETY: the parameter is a table's in the root signature set before, and the table lies in the heap set before.
        unsafe { (self.table.set_compute_root_descriptor_table)(self.list, parameter, at) };
    }

    fn dispatch(self, across: u32, down: u32) {
        // SAFETY: the pipeline and all it reads and writes are set.
        unsafe { (self.table.dispatch)(self.list, across, down, 1) };
    }

    fn set_indices(self, view: &D3d12IndexBufferView) {
        // SAFETY: the view names a live buffer and outlives the call.
        unsafe { (self.table.ia_set_index_buffer)(self.list, view) };
    }

    /// Runs up to `most` commands that lie at the first place, as many as
    /// stand at the second.
    fn execute(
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

    fn copy(
        self,
        (to, to_at): (*mut c_void, u64),
        (from, from_at): (*mut c_void, u64),
        bytes: u64,
    ) {
        // SAFETY: both buffers are live and hold this many bytes from these places on.
        unsafe { (self.table.copy_buffer_region)(self.list, to, to_at, from, from_at, bytes) };
    }

    /// Changes buffers from one state to another, each named with both.
    fn change<const N: usize>(self, changes: &[(*mut c_void, (i32, i32)); N]) {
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
    fn wait_for_writes(self) {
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
        // SAFETY: this many barriers in an array that outlives the call, each of a live buffer that is in the state it names, or of none.
        unsafe { (self.table.resource_barrier)(self.list, count, barriers.as_ptr()) };
    }
}

#[cfg(test)]
mod tests;
