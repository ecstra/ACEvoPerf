//! The check's own lists on the graphics card and the work that fills them.
//! All of a frame's numbers come from the addresses the game draws with, so
//! nothing here can be out of step with its corners.

use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::Arc;

use acevo_sys::d3d12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_INDIRECT_ARGUMENT_TYPE_CONSTANT,
    D3D12_INDIRECT_ARGUMENT_TYPE_CONSTANT_BUFFER_VIEW, D3D12_INDIRECT_ARGUMENT_TYPE_DISPATCH,
    D3D12_INDIRECT_ARGUMENT_TYPE_DRAW_INDEXED, D3D12_INDIRECT_ARGUMENT_TYPE_SHADER_RESOURCE_VIEW,
    D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE,
    D3D12_RESOURCE_STATE_DEPTH_WRITE, D3D12_RESOURCE_STATE_INDEX_BUFFER,
    D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
    D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3d12IndirectArgumentDesc,
};

use super::frame::{Frame, Picture, Shared};
use super::needs::{FEWEST_GUESS, FEWEST_LOOK, Needs};
use super::plan::{
    COMMAND_BYTES, KEY_PLACES, Levels, Room, SHOWN_BYTES, Tables, Totals, View, packed, row_bytes,
};
use super::recorder::{CONSTANTS, Recorder};
use crate::gpu_timer::com::{self, Heap, Owned};

/// How many frames' checks may be with the card or on their way at once.
const SLOTS: u32 = 4;

/// The threads of a group that goes over the draws, or over the table that
/// finds one.
const GROUP: u32 = 64;

/// The bytes the shaders keep for each draw that has work.
const WORK_BYTES: u32 = 48;

/// Where the root signature in `check.hlsl` has each thing.
const FRAME_VALUES: u32 = 1;
const PASS_VALUES: u32 = 2;
const DEPTH_DRAWS: u32 = 3;
const COMMANDS: u32 = 4;
/// The corners, the indices and the list of things of one draw.
const OF_A_DRAW: [u32; 3] = [5, 6, 7];
const ROWS: u32 = 8;
const MAIN_DRAWS: u32 = 9;
const OUTPUTS: u32 = 10;
const THINGS: u32 = 18;
/// The values of the model one draw has, and all entries of the game's heap.
const MODEL_VALUES: u32 = 19;
const TABLES: u32 = 20;
/// The own values of the things that stand once.
const OWN_VALUES: u32 = 21;

/// Where the one in `gather.hlsl` has the rows it writes and the depth it
/// reads, and the pixels one of its groups goes over on each side.
const GATHERED: u32 = 1;
const GATHERED_FROM: u32 = 2;
const GATHER_GROUP: u32 = 8;

/// The states the check's lists go through.
const COMMON: i32 = D3D12_RESOURCE_STATE_COMMON;
const WRITTEN: i32 = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
const COPIED: i32 = D3D12_RESOURCE_STATE_COPY_SOURCE;
const FILLED: i32 = D3D12_RESOURCE_STATE_COPY_DEST;
const ASKED: i32 = D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT;
const DRAWN: i32 = D3D12_RESOURCE_STATE_INDEX_BUFFER;
const READ: i32 = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
const DEPTH: i32 = D3D12_RESOURCE_STATE_DEPTH_WRITE;

/// The check's compiled shaders. The first two have a root signature of their
/// own, and all others share one.
#[derive(Clone, Copy, Debug)]
pub struct Shaders {
    /// Reads the depth so far where it cannot be copied, a part of one with a
    /// single sample a pixel, and one with several.
    pub gather: &'static [u8],
    pub gather_samples: &'static [u8],
    /// Empties what a frame before left.
    pub start: &'static [u8],
    /// Asks for the work of each draw of the depth passes.
    pub prepare: &'static [u8],
    /// Asks for what showed in the frame before.
    pub guess: &'static [u8],
    /// Makes the levels of the depth so far.
    pub levels: &'static [u8],
    /// Looks at the triangles against those and keeps which ones show, for one
    /// sample a pixel and one eye, and for all else.
    pub look: &'static [u8],
    pub look_ways: &'static [u8],
    /// The guess and both kinds of look for the things that stand once.
    pub guess_alone: &'static [u8],
    pub look_alone: &'static [u8],
    pub look_alone_ways: &'static [u8],
    /// Sends back what had no room.
    pub settle: &'static [u8],
    /// Hands what was found on to the main pass.
    pub carry: &'static [u8],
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
    /// The table with the places of the things, and the heap it lies in, a
    /// live `ID3D12DescriptorHeap`.
    pub(crate) things: u64,
    pub(crate) heap: *mut c_void,
    /// Where the entries of that heap lie.
    pub(crate) tables: Tables,
}

// SAFETY: the heap is free threaded, and the rest are the card's own addresses.
unsafe impl Send for Values {}

/// The lists of the check's own that a frame needs, all closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Lists {
    /// Goes before the depth passes.
    pub(crate) guess: *mut c_void,
    /// Go behind them in this order, the second look and then what draws the
    /// triangles it found.
    pub(crate) look: Vec<*mut c_void>,
    /// Goes before the main pass.
    pub(crate) carry: *mut c_void,
}

/// What a frame's check needs until the card is done with it.
struct Slot {
    /// Its place in the heap of depths.
    number: u32,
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
    fn new(device: *mut c_void, number: u32, room: Room, frame: Frame) -> Option<Slot> {
        let counted = com::create_readback(device, room.count_bytes())?;
        let bytes = usize::try_from(room.count_bytes()).ok()?;
        let words = com::map(counted.as_ptr(), bytes)?.cast();
        Some(Slot {
            number,
            frame: Arc::new(frame),
            allocator: com::create_allocator(device, D3D12_COMMAND_LIST_TYPE_DIRECT)?,
            counted,
            words,
            count: bytes / 4,
            done_at: 0,
            unread: false,
        })
    }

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
        let totals = counted.first_chunk().copied()?;
        let [draws, _] = self.frame.draws();
        Some(Totals {
            draws,
            boxed: self.frame.boxed(),
            once: u32::try_from(self.frame.alone_work().count()).unwrap_or(u32::MAX),
            ..Totals::read(totals, self.frame.commands())
        })
    }
}

struct Pipelines {
    start: Owned,
    prepare: Owned,
    guess: Owned,
    levels: Owned,
    look: Owned,
    look_ways: Owned,
    guess_alone: Owned,
    look_alone: Owned,
    look_alone_ways: Owned,
    settle: Owned,
    carry: Owned,
}

/// What reads the depth of a view that cannot be copied.
struct Gather {
    signature: Owned,
    part: Owned,
    samples: Owned,
    /// A place for the depth of each frame on its way.
    depths: Heap,
}

/// What the shaders write, each in the card's own memory.
struct Buffers {
    corners: Owned,
    drawn: Owned,
    counts: Owned,
    work: Owned,
    masks: Owned,
    keys: Owned,
    /// Which triangles showed in the last frames, the one thing here that a
    /// frame leaves to the next.
    shown: Owned,
    /// How many draws have work, which the count goes on past.
    found: Owned,
}

/// The pipelines and lists of the check of one view on the graphics card.
pub(crate) struct Card {
    device: Owned,
    room: Room,
    signature: Owned,
    pipelines: Pipelines,
    gather: Gather,
    /// How the card reads the work of one draw.
    each: Owned,
    buffers: Buffers,
    picture: Option<Picture>,
    /// The one used longest ago first.
    slots: Vec<Slot>,
    /// The guess, the second look and the handing on.
    lists: [Owned; 3],
    fence: Owned,
    asked: u64,
}

impl Card {
    /// Makes all of it on this live device. The shaders are built here, which
    /// takes the driver a moment.
    pub(crate) fn on(device: Owned, shaders: &Shaders, room: Room) -> Result<Card, CardError> {
        let at = device.as_ptr();
        let signature = com::create_root_signature(at, shaders.guess)
            .ok_or(CardError("the check's root signature"))?;
        let made = |signature: &Owned, shader: &[u8], name| {
            com::create_compute_pipeline(at, signature.as_ptr(), shader).ok_or(CardError(name))
        };
        let gathers = com::create_root_signature(at, shaders.gather)
            .ok_or(CardError("the root signature for the depth of a view"))?;
        let gather = Gather {
            part: made(
                &gathers,
                shaders.gather,
                "the shader for the depth of a view",
            )?,
            samples: made(
                &gathers,
                shaders.gather_samples,
                "the shader for a depth with several samples",
            )?,
            signature: gathers,
            depths: com::create_shader_heap(at, SLOTS)
                .ok_or(CardError("the places for the depths"))?,
        };
        let pipeline = |shader: &[u8], name| made(&signature, shader, name);
        let pipelines = Pipelines {
            start: pipeline(shaders.start, "the shader that empties the lists")?,
            prepare: pipeline(shaders.prepare, "the shader that asks for the work")?,
            guess: pipeline(shaders.guess, "the shader that guesses")?,
            levels: pipeline(shaders.levels, "the shader for the levels of the depth")?,
            look: pipeline(shaders.look, "the shader that looks at the triangles")?,
            look_ways: pipeline(shaders.look_ways, "the shader that looks with both eyes")?,
            guess_alone: pipeline(shaders.guess_alone, "the shader that guesses at a house")?,
            look_alone: pipeline(shaders.look_alone, "the shader that looks at a house")?,
            look_alone_ways: pipeline(
                shaders.look_alone_ways,
                "the shader that looks at a house with both eyes",
            )?,
            settle: pipeline(shaders.settle, "the shader that sends draws back")?,
            carry: pipeline(shaders.carry, "the shader that hands them on")?,
        };
        let buffer = |bytes: u64, name| com::create_card_buffer(at, bytes).ok_or(CardError(name));
        let buffers = Buffers {
            corners: buffer(room.corner_bytes(), "the list of corners")?,
            drawn: buffer(room.command_bytes(), "the list of commands")?,
            counts: buffer(room.count_bytes(), "the draws' counts")?,
            work: buffer(
                u64::from(room.draws) * u64::from(WORK_BYTES),
                "the list of work",
            )?,
            masks: buffer(room.mask_bytes(), "the notes of the guess")?,
            keys: buffer(room.key_bytes(), "the table of the draws")?,
            shown: buffer(SHOWN_BYTES, "the table of what showed")?,
            found: buffer(4, "the count of the work")?,
        };
        let each =
            work_signature(at, &signature).ok_or(CardError("the work's command signature"))?;
        let plain = plain_signature(at).ok_or(CardError("a plain draw's command signature"))?;
        let shared = Shared {
            corners: &buffers.corners,
            drawn: &buffers.drawn,
            counts: &buffers.counts,
            plain: &plain,
        };
        let needs = Arc::new([FEWEST_GUESS, FEWEST_LOOK].map(Needs::new));
        let slots = (0..SLOTS)
            .map(|number| Slot::new(at, number, room, Frame::new(at, room, shared, &needs)?))
            .collect::<Option<Vec<Slot>>>()
            .ok_or(CardError("the memory for the draws"))?;
        let list = |name| {
            let slot = slots.first()?;
            let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let list = com::create_list(at, kind, slot.allocator.as_ptr())?;
            // the name only helps whoever looks at a frame with a tool
            com::set_name(list.as_ptr(), name);
            Some(list)
        };
        let missing = CardError("a command list");
        let lists = [
            list("acevo visible triangles, guess").ok_or(missing)?,
            list("acevo visible triangles, second look").ok_or(missing)?,
            list("acevo visible triangles, main").ok_or(missing)?,
        ];
        let fence = com::create_fence(at).ok_or(CardError("a fence"))?;
        Ok(Card {
            device,
            room,
            signature,
            pipelines,
            gather,
            each,
            buffers,
            picture: None,
            slots,
            lists,
            fence,
            asked: 0,
        })
    }

    /// Starts a frame of this view, whose depth lies in this live texture and
    /// the materials of its draws in these tables, and answers the totals of the frame that had its place before. None where
    /// the card is behind, so the game draws this one itself.
    pub(crate) fn open(
        &mut self,
        view: View,
        depth: *mut c_void,
        tables: Tables,
    ) -> Option<(Arc<Frame>, Option<Totals>)> {
        let picture = self.picture_of(view.size)?;
        let done = com::completed(self.fence.as_ptr());
        let number = self.slots.iter_mut().position(|slot| {
            // a frame somebody still holds is on its way
            slot.done_at <= done && Arc::get_mut(&mut slot.frame).is_some()
        })?;
        let mut slot = self.slots.remove(number);
        let totals = slot.take_totals();
        let started =
            Arc::get_mut(&mut slot.frame).map(|frame| frame.start(picture, view, (depth, tables)));
        let frame = Arc::clone(&slot.frame);
        self.slots.push(slot);
        started.map(|()| (frame, totals))
    }

    /// The memory for a picture of this size, made anew where the one there
    /// is of another size. A frame on its way keeps the old one alive.
    fn picture_of(&mut self, size: [u32; 2]) -> Option<Picture> {
        if let Some(held) = self.picture.as_ref().filter(|held| held.size == size) {
            return Some(held.clone());
        }
        let levels = Levels::of(size)?;
        let [wide, high] = size;
        let rows = u64::from(row_bytes(wide)) * u64::from(high);
        let device = self.device.as_ptr();
        let picture = Picture {
            size,
            levels,
            levels_buffer: com::create_card_buffer(device, levels.bytes())?,
            rows: com::create_card_buffer(device, rows)?,
        };
        self.picture = Some(picture.clone());
        Some(picture)
    }

    /// The bytes it holds on the card, without what a picture takes.
    pub(super) fn bytes(&self) -> u64 {
        let room = self.room;
        room.corner_bytes()
            + room.command_bytes()
            + room.count_bytes()
            + room.mask_bytes()
            + room.key_bytes()
            + SHOWN_BYTES
    }

    /// Records the check of the frame's draws, in lists that have to go to
    /// the card in one call with all of the frame's own. None where the frame
    /// has no draws of the check's.
    pub(crate) fn record(
        &mut self,
        frame: &Arc<Frame>,
        values: &Values,
    ) -> Result<Option<Lists>, CardError> {
        let [depth_draws, main_draws] = frame.draws();
        if depth_draws + main_draws == 0 {
            return Ok(None);
        }
        let failed = CardError("the lists of a frame's check");
        let own = |slot: &&Slot| Arc::ptr_eq(&slot.frame, frame);
        let slot = self.slots.iter().find(own).ok_or(failed)?;
        let (own_values, pieces) = frame.alone();
        let work = Work {
            card: self,
            frame,
            values,
            picture: frame.picture.as_ref().ok_or(failed)?,
            counted: slot.counted.as_ptr(),
            depth_draws,
            main_draws,
            place: slot.number * self.gather.depths.step,
            own_values,
            pieces,
        };
        if !frame.view.is_copied() {
            let place = self.gather.depths.cpu_start + work.place as usize;
            let device = self.device.as_ptr();
            com::see_depth(device, frame.depth, frame.view.samples, place);
        }
        let allocator = slot.allocator.as_ptr();
        if !com::reset_allocator(allocator) {
            return Err(failed);
        }
        // one after the other, since they share the allocator
        let record = |list: &Owned, into: &dyn Fn(Recorder)| {
            let list = list.as_ptr();
            if !com::reopen(list, allocator) {
                return Err(failed);
            }
            into(Recorder::of(list));
            com::close(list).then_some(list).ok_or(failed)
        };
        let [guess, look, carry] = &self.lists;
        let guess = record(guess, &|list| work.guess(list))?;
        let look = if depth_draws == 0 {
            Vec::new()
        } else {
            let mut own = vec![record(look, &|list| work.look(list))?];
            own.extend(frame.second_lists().ok_or(failed)?);
            own
        };
        let carry = record(carry, &|list| work.carry(list))?;
        Ok(Some(Lists { guess, look, carry }))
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
        let Buffers {
            corners,
            drawn,
            counts,
            ..
        } = &self.buffers;
        [
            (corners.as_ptr(), self.room.corner_bytes()),
            (drawn.as_ptr(), self.room.command_bytes()),
            (counts.as_ptr(), self.room.count_bytes()),
        ]
    }
}

/// What the recording of one frame's check needs.
struct Work<'a> {
    card: &'a Card,
    frame: &'a Frame,
    values: &'a Values,
    picture: &'a Picture,
    counted: *mut c_void,
    depth_draws: u32,
    main_draws: u32,
    /// How far into the heap of depths its own lies, in bytes.
    place: u32,
    /// The lowest of the own values of the things that stand once, where
    /// there are any, and how many of their pieces have notes and are handed
    /// out.
    own_values: Option<u64>,
    pieces: [u32; 2],
}

/// The lower half of an address.
fn lower_half(address: u64) -> u32 {
    u32::try_from(address & u64::from(u32::MAX)).unwrap_or_default()
}

impl Work<'_> {
    /// Sets all the shaders read and write but for the rows of the depth so
    /// far, which are filled between the two looks.
    fn bind(&self, list: Recorder) {
        let (card, values) = (self.card, self.values);
        let own = &card.buffers;
        let depth_table = self.frame.depth_table.address();
        // where one of these is null nothing reads it, and it still has to name something
        let (commands, things) = self.frame.buffers();
        let (commands, things) = if commands.is_null() {
            (depth_table, depth_table)
        } else {
            (com::gpu_address(commands), things)
        };
        list.set_heap(values.heap);
        list.set_root(card.signature.as_ptr());
        self.set_constants(list);
        list.set_values(FRAME_VALUES, values.frame);
        list.set_values(PASS_VALUES, values.pass);
        list.set_input(DEPTH_DRAWS, depth_table);
        list.set_input(COMMANDS, commands);
        // the work of a draw names its own ones, and all draws have one list of things
        let [vertices, indices, all_things] = OF_A_DRAW;
        list.set_input(vertices, depth_table);
        list.set_input(indices, depth_table);
        list.set_input(all_things, things);
        list.set_input(OWN_VALUES, self.own_values.unwrap_or(depth_table));
        list.set_input(ROWS, depth_table);
        list.set_input(MAIN_DRAWS, self.frame.main_table.address());
        let outputs = [
            &own.corners,
            &own.drawn,
            &own.counts,
            &own.work,
            &self.picture.levels_buffer,
            &own.masks,
            &own.keys,
            &own.shown,
        ];
        for (parameter, output) in (OUTPUTS..).zip(outputs) {
            list.set_output(parameter, com::gpu_address(output.as_ptr()));
        }
        list.set_table(THINGS, values.things);
        // the work names the model's own ones here too
        list.set_values(MODEL_VALUES, values.pass);
        list.set_table(TABLES, values.tables.start);
    }

    fn set_constants(&self, list: Recorder) {
        let room = self.card.room;
        // eight bits of it are enough to tell the last frame from older ones
        let [frame_number, ..] = self.card.asked.to_le_bytes();
        // the shaders reckon with the lower half of an address alone
        let own_values = lower_half(self.own_values.unwrap_or_default());
        let [noted, handed_out] = self.pieces;
        list.set_constants(&[
            0,
            self.depth_draws,
            room.draws,
            room.words,
            room.masks,
            packed(self.picture.size),
            u32::from(frame_number),
            self.frame.view.ways(),
            own_values,
            noted,
            handed_out,
        ]);
    }

    /// Runs this shader for all pieces of each thing that stands once. The
    /// second look has the rows of the depth so far.
    fn go_over_what_stands_once(&self, list: Recorder, shader: &Owned, rows: Option<u64>) {
        let mut works = self.frame.alone_work().peekable();
        if works.peek().is_none() {
            return;
        }
        // what the work of the others set is gone after it
        self.bind(list);
        if let Some(rows) = rows {
            list.set_input(ROWS, rows);
        }
        list.set_pipeline(shader);
        let [vertices, indices, _] = OF_A_DRAW;
        for work in works {
            list.set_constants(&[work.number]);
            list.set_input(vertices, work.vertices);
            list.set_input(indices, work.indices);
            list.dispatch(work.pieces, 1);
        }
        list.wait_for_writes();
    }

    /// Asks for what showed lately of all draws of the depth passes.
    fn guess(&self, list: Recorder) {
        let Buffers {
            corners,
            drawn,
            counts,
            work,
            masks,
            keys,
            shown,
            found,
        } = &self.card.buffers;
        let pipelines = &self.card.pipelines;
        // the game's culling wrote the commands and lists that are read here
        list.wait_for_writes();
        // a buffer goes back to the common state after each frame
        let all = [
            corners,
            drawn,
            counts,
            work,
            masks,
            keys,
            shown,
            &self.picture.levels_buffer,
        ];
        list.change(&all.map(|buffer| (buffer.as_ptr(), (COMMON, WRITTEN))));
        self.bind(list);
        list.set_pipeline(&pipelines.start);
        list.dispatch(KEY_PLACES.div_ceil(GROUP), 1);
        list.wait_for_writes();
        if self.depth_draws != 0 {
            list.set_pipeline(&pipelines.prepare);
            list.dispatch(self.depth_draws, 1);
            list.wait_for_writes();
            // the number of the work is copied aside, since the buffer it stands in goes on being written
            list.change(&[
                (work.as_ptr(), (WRITTEN, ASKED)),
                (counts.as_ptr(), (WRITTEN, COPIED)),
            ]);
            list.copy((found.as_ptr(), 0), (counts.as_ptr(), 4), 4);
            list.change(&[
                (counts.as_ptr(), (COPIED, WRITTEN)),
                (found.as_ptr(), (FILLED, ASKED)),
            ]);
            self.go_over_the_work(list, &pipelines.guess);
            self.go_over_what_stands_once(list, &pipelines.guess_alone, None);
        }
        self.hand_out(list, (WRITTEN, DRAWN), (WRITTEN, ASKED));
    }

    /// Looks at all triangles against the depth so far, for what the guess
    /// left out and for the guess of the next frame.
    fn look(&self, list: Recorder) {
        let pipelines = &self.card.pipelines;
        let (rows, depth) = (self.picture.rows.as_ptr(), self.frame.depth);
        if self.frame.view.is_copied() {
            list.change(&[(depth, (DEPTH, COPIED))]);
            list.copy_depth(rows, depth, self.picture.size);
            list.change(&[(depth, (COPIED, DEPTH)), (rows, (FILLED, READ))]);
        } else {
            list.change(&[(depth, (DEPTH, READ)), (rows, (COMMON, WRITTEN))]);
            self.gather(list);
            list.change(&[(depth, (READ, DEPTH)), (rows, (WRITTEN, READ))]);
        }
        self.hand_out(list, (DRAWN, WRITTEN), (ASKED, WRITTEN));
        self.bind(list);
        list.set_input(ROWS, com::gpu_address(rows));
        list.set_pipeline(&pipelines.levels);
        for (level, [across, down]) in self.picture.levels.groups() {
            list.set_constants(&[level]);
            list.dispatch(across, down);
            list.wait_for_writes();
        }
        let [look, look_alone] = if self.frame.view.ways() == 0 {
            [&pipelines.look, &pipelines.look_alone]
        } else {
            [&pipelines.look_ways, &pipelines.look_alone_ways]
        };
        self.go_over_the_work(list, look);
        self.go_over_what_stands_once(list, look_alone, Some(com::gpu_address(rows)));
        // what the work set is gone after it, the first constant among them
        self.set_constants(list);
        list.set_pipeline(&pipelines.settle);
        list.dispatch(self.depth_draws.div_ceil(GROUP), 1);
        self.hand_out(list, (WRITTEN, DRAWN), (WRITTEN, ASKED));
    }

    /// Reads the view's part of the depth so far into its rows.
    fn gather(&self, list: Recorder) {
        let (view, own) = (&self.frame.view, &self.card.gather);
        let ([left, top], [wide, high]) = (view.at, view.size);
        list.set_heap(own.depths.object.as_ptr());
        list.set_root(own.signature.as_ptr());
        list.set_pipeline(if view.samples > 1 {
            &own.samples
        } else {
            &own.part
        });
        list.set_constants(&[left, top, wide, high]);
        list.set_output(GATHERED, com::gpu_address(self.picture.rows.as_ptr()));
        list.set_table(GATHERED_FROM, own.depths.gpu_start + u64::from(self.place));
        list.dispatch(wide.div_ceil(GATHER_GROUP), high.div_ceil(GATHER_GROUP));
    }

    /// Hands what both found on to the main pass and what was counted to the
    /// processor.
    fn carry(&self, list: Recorder) {
        let Buffers { drawn, counts, .. } = &self.card.buffers;
        let (drawn, counts) = (drawn.as_ptr(), counts.as_ptr());
        list.change(&[(drawn, (ASKED, WRITTEN)), (counts, (ASKED, WRITTEN))]);
        if self.main_draws != 0 {
            self.bind(list);
            list.set_pipeline(&self.card.pipelines.carry);
            list.dispatch(self.main_draws, 1);
        }
        list.change(&[(drawn, (WRITTEN, ASKED)), (counts, (WRITTEN, COPIED))]);
        list.copy((self.counted, 0), (counts, 0), self.card.room.count_bytes());
        list.change(&[(counts, (COPIED, ASKED))]);
    }

    /// Runs this shader for each draw that has work.
    fn go_over_the_work(&self, list: Recorder, shader: &Owned) {
        let Buffers { work, found, .. } = &self.card.buffers;
        list.set_pipeline(shader);
        list.execute(
            self.card.each.as_ptr(),
            self.depth_draws,
            (work.as_ptr(), 0),
            (found.as_ptr(), 0),
        );
        list.wait_for_writes();
    }

    /// Changes the list of corners as said first, and the commands and the
    /// counts as said second.
    fn hand_out(&self, list: Recorder, corners: (i32, i32), rest: (i32, i32)) {
        let own = &self.card.buffers;
        list.change(&[
            (own.corners.as_ptr(), corners),
            (own.drawn.as_ptr(), rest),
            (own.counts.as_ptr(), rest),
        ]);
    }
}

/// Commands of the check's that are a draw and change nothing else, so every
/// driver runs them as they are.
fn plain_signature(device: *mut c_void) -> Option<Owned> {
    let draw = D3d12IndirectArgumentDesc {
        kind: D3D12_INDIRECT_ARGUMENT_TYPE_DRAW_INDEXED,
        ..D3d12IndirectArgumentDesc::default()
    };
    com::create_command_signature(device, ptr::null_mut(), COMMAND_BYTES, &[draw])
}

/// A draw's work is its number, where its corners, indices and things and its
/// model's values lie, and its groups. Direct3D takes the parameters in the
/// order they stand in.
fn work_signature(device: *mut c_void, root: &Owned) -> Option<Owned> {
    let view = |parameter| D3d12IndirectArgumentDesc {
        kind: D3D12_INDIRECT_ARGUMENT_TYPE_SHADER_RESOURCE_VIEW,
        parameter,
        ..D3d12IndirectArgumentDesc::default()
    };
    let [vertices, indices, things] = OF_A_DRAW.map(view);
    let model = D3d12IndirectArgumentDesc {
        kind: D3D12_INDIRECT_ARGUMENT_TYPE_CONSTANT_BUFFER_VIEW,
        ..view(MODEL_VALUES)
    };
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
        model,
        D3d12IndirectArgumentDesc {
            kind: D3D12_INDIRECT_ARGUMENT_TYPE_DISPATCH,
            ..D3d12IndirectArgumentDesc::default()
        },
    ];
    com::create_command_signature(device, root.as_ptr(), WORK_BYTES, &arguments)
}
