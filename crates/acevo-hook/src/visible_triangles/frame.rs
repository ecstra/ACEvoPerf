//! The check's part of one frame, the draws it takes on the game's own
//! threads and what it records in their place.

use std::ffi::c_void;
use std::mem::offset_of;
use std::ptr::{self, NonNull};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use acevo_sys::d3d12::{D3D12_COMMAND_LIST_TYPE_DIRECT, D3d12IndexBufferView};

use super::needs::Needs;
use super::plan::{
    COMMAND_BYTES, DepthEntry, Levels, MainEntry, Place, Room, Shares, Tables, View, depth_entry,
    depth_entry_alone, is_checked, main_entry, main_entry_alone, pieces_of,
};
use super::recorder::Recorder;
use crate::gpu_timer::com::{self, Owned};
use crate::model_lists;
use crate::pass_draws::{Call, Draw, Holder, Indices, One, OneCall};

/// How many lists of the check's own a frame's depth passes may be told to.
/// The game records them on eight threads at most.
const ECHOES: usize = 16;

/// Memory the processor writes and the card reads, for the entries of one
/// frame's draws.
pub(super) struct Table<T> {
    object: Owned,
    entries: NonNull<T>,
    count: u32,
}

impl<T: Copy> Table<T> {
    fn new(device: *mut c_void, count: u32) -> Option<Table<T>> {
        let bytes = u64::from(count) * size_of::<T>() as u64;
        let object = com::create_upload(device, bytes)?;
        let entries = com::map(object.as_ptr(), 0)?.cast();
        Some(Table {
            object,
            entries,
            count,
        })
    }

    /// The card's address of it.
    pub(super) fn address(&self) -> u64 {
        com::gpu_address(self.object.as_ptr())
    }

    /// The buffer it lies in, and where in there the part of the entry with
    /// this number stands that starts so many bytes into it.
    fn place(&self, number: u32, part: usize) -> (*mut c_void, u64) {
        let entry = u64::from(number) * size_of::<T>() as u64;
        (self.object.as_ptr(), entry + part as u64)
    }

    /// Writes the entry with this number, which nobody else writes in this
    /// frame.
    fn write(&self, number: u32, entry: T) {
        if number < self.count {
            // SAFETY: the number lies inside the mapping, as checked.
            let place = unsafe { self.entries.add(number as usize) };
            // SAFETY: the place is mapped for as long as the object lives, the card is done with it, and each number is given out once a frame.
            unsafe { place.write(entry) };
        }
    }
}

/// A list of the check's own that is told all the game tells one of a depth
/// pass, and draws what the second look finds.
pub(super) struct Echo {
    allocator: Owned,
    list: Owned,
    holder: Holder,
    /// Whether it draws anything, and whether it was closed without a fault.
    draws: AtomicBool,
    closed: AtomicBool,
}

impl Echo {
    fn new(device: *mut c_void) -> Option<Echo> {
        let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let allocator = com::create_allocator(device, kind)?;
        let list = com::create_list(device, kind, allocator.as_ptr())?;
        com::set_name(list.as_ptr(), "acevo depth, second look");
        let holder = Holder::of(list.as_ptr());
        Some(Echo {
            allocator,
            list,
            holder,
            draws: AtomicBool::new(false),
            closed: AtomicBool::new(false),
        })
    }

    fn open(&self) -> bool {
        self.draws.store(false, Ordering::Relaxed);
        self.closed.store(false, Ordering::Relaxed);
        self.holder.opened();
        com::reset_allocator(self.allocator.as_ptr())
            && com::reopen(self.list.as_ptr(), self.allocator.as_ptr())
    }
}

/// The memory made for a picture of one size, held until the card is done
/// with the frame.
#[derive(Clone)]
pub(super) struct Picture {
    pub(super) size: [u32; 2],
    pub(super) levels: Levels,
    /// The levels of its depth, and the depth itself row by row.
    pub(super) levels_buffer: Owned,
    pub(super) rows: Owned,
}

/// The lists all frames share, the corners, the commands and the counts, and
/// how the card reads a command that is a draw and nothing else.
#[derive(Clone, Copy)]
pub(super) struct Shared<'a> {
    pub(super) corners: &'a Owned,
    pub(super) drawn: &'a Owned,
    pub(super) counts: &'a Owned,
    pub(super) plain: &'a Owned,
}

/// How far into a command of the check's the draw itself stands, and how far
/// into an entry what the game asked for.
const DRAW_AT: u64 = 8;
const ASKED_IN_DEPTH: usize = offset_of!(DepthEntry, asked);
const ASKED_IN_MAIN: usize = offset_of!(MainEntry, asked);

/// What the processor hands out for a draw of the depth passes, no pieces for
/// one whose work the card counts.
#[derive(Default)]
struct Alone {
    vertices: AtomicU64,
    indices: AtomicU64,
    pieces: AtomicU32,
}

/// The same once all of a frame's draws are in, with the draw's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AloneWork {
    pub(super) number: u32,
    pub(super) vertices: u64,
    pub(super) indices: u64,
    pub(super) pieces: u32,
}

/// How far the own values of the things that stand once may lie from those of
/// the first, so any two are less than the 4 GB apart a shader can reach.
const VALUES_REACH: u64 = 1 << 31;

/// What each model needed lately in the guess and in the second look.
pub(super) type BothNeeds = [Needs; 2];

/// Which pass has a draw. For one of the depth passes, where the boxes around
/// its triangles start behind its list, if they have any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum In {
    Depth(Option<u32>),
    Main,
}

/// The check's part of one frame.
pub(crate) struct Frame {
    room: Room,
    pub(super) depth_table: Table<DepthEntry>,
    pub(super) main_table: Table<MainEntry>,
    corners: D3d12IndexBufferView,
    drawn: Owned,
    counts: Owned,
    plain: Owned,
    /// How much of the room is given out.
    shares: Shares,
    needs: Arc<BothNeeds>,
    /// The model of each draw of the depth passes, nought for a thing that
    /// stands once, whose needs are known from the start.
    models: Box<[AtomicU64]>,
    /// And what the processor hands out for it.
    alone: Box<[Alone]>,
    /// How many of them have boxes.
    boxed: AtomicU32,
    /// The card's address of the own values of the first thing that stands
    /// once, and the lowest of all of them, nought as long as there is none.
    first_values: AtomicU64,
    lowest_values: AtomicU64,
    /// The game's buffer of commands, and the card's address of its list of
    /// things. All draws of a frame share both.
    commands: AtomicPtr<c_void>,
    things: AtomicU64,
    /// Where the tables of the game's materials lie.
    tables: Tables,
    pub(super) picture: Option<Picture>,
    /// Which view it is of, and the texture its depth passes draw into, the
    /// game's own.
    pub(super) view: View,
    pub(super) depth: *mut c_void,
    echoes: Box<[Echo]>,
    /// How many of them were asked for.
    echoed: AtomicUsize,
}

// SAFETY: what it holds is free threaded or used by one thread at a time, the mapped tables belong to the objects beside them, and no more than one thread writes an entry of them or tells an echo anything, the one that was given its number.
unsafe impl Send for Frame {}
// SAFETY: as above.
unsafe impl Sync for Frame {}

impl Frame {
    pub(super) fn new(
        device: *mut c_void,
        room: Room,
        shared: Shared,
        needs: &Arc<BothNeeds>,
    ) -> Option<Frame> {
        Some(Frame {
            room,
            depth_table: Table::new(device, room.draws)?,
            main_table: Table::new(device, room.draws)?,
            corners: D3d12IndexBufferView {
                at: com::gpu_address(shared.corners.as_ptr()),
                bytes: u32::try_from(room.corner_bytes()).ok()?,
                format: acevo_sys::d3d12::DXGI_FORMAT_R16_UINT,
            },
            drawn: shared.drawn.clone(),
            counts: shared.counts.clone(),
            plain: shared.plain.clone(),
            shares: Shares::default(),
            needs: Arc::clone(needs),
            models: (0..room.draws).map(|_| AtomicU64::new(0)).collect(),
            alone: (0..room.draws).map(|_| Alone::default()).collect(),
            boxed: AtomicU32::new(0),
            first_values: AtomicU64::new(0),
            lowest_values: AtomicU64::new(u64::MAX),
            commands: AtomicPtr::new(ptr::null_mut()),
            things: AtomicU64::new(0),
            tables: Tables::default(),
            picture: None,
            view: View::default(),
            depth: ptr::null_mut(),
            echoes: (0..ECHOES)
                .map(|_| Echo::new(device))
                .collect::<Option<_>>()?,
            echoed: AtomicUsize::new(0),
        })
    }

    /// Starts it anew for a view whose depth lies in this live texture, with
    /// the materials of its draws in these tables.
    pub(super) fn start(
        &mut self,
        picture: Picture,
        view: View,
        (depth, tables): (*mut c_void, Tables),
    ) {
        self.shares = Shares::default();
        self.boxed = AtomicU32::new(0);
        self.commands = AtomicPtr::new(ptr::null_mut());
        self.things = AtomicU64::new(0);
        self.first_values = AtomicU64::new(0);
        self.lowest_values = AtomicU64::new(u64::MAX);
        self.tables = tables;
        self.picture = Some(picture);
        self.view = view;
        self.depth = depth;
        self.echoed = AtomicUsize::new(0);
    }

    /// Opens a list of the check's own for a stretch of a depth pass. Answers
    /// its number, or none where there is none left.
    pub(super) fn open_echo(&self) -> Option<usize> {
        let number = self.echoed.fetch_add(1, Ordering::AcqRel);
        self.echoes.get(number)?.open().then_some(number)
    }

    /// Where the holder of that list lies.
    pub(super) fn echo_holder(&self, number: usize) -> Option<usize> {
        self.echoes.get(number).map(|echo| echo.holder.address())
    }

    pub(super) fn close_echo(&self, number: usize) {
        if let Some(echo) = self.echoes.get(number) {
            let closed = com::close(echo.list.as_ptr());
            echo.closed.store(closed, Ordering::Release);
        }
    }

    /// The lists of the check's own that draw something, or none where one of
    /// them is not whole.
    pub(super) fn second_lists(&self) -> Option<Vec<*mut c_void>> {
        let own = self.echoes.iter().take(self.echoed.load(Ordering::Acquire));
        own.filter(|echo| echo.draws.load(Ordering::Acquire))
            .map(|echo| {
                let closed = echo.closed.load(Ordering::Acquire);
                closed.then_some(echo.list.as_ptr())
            })
            .collect()
    }

    /// Has the check look at the triangles of a draw of a depth pass. What
    /// the guess keeps is drawn in the draw's place, and what the second look
    /// adds by the check's own list with this number, or the whole model
    /// where that had no room. Answers whether it did.
    pub(super) fn draw_depth(&self, draw: &Draw, call: &Call, echo: usize) -> bool {
        self.with_echo(echo, |second| self.record_depth(draw, call, second))
    }

    /// The same for a thing that stands once.
    pub(super) fn draw_depth_alone(&self, one: &One, call: &OneCall, echo: usize) -> bool {
        self.with_echo(echo, |second| self.record_depth_alone(one, call, second))
    }

    /// Records into the open list with this number too, which goes to the
    /// card only where that answers yes.
    fn with_echo(&self, echo: usize, record: impl FnOnce(*mut c_void) -> bool) -> bool {
        let Some(echo) = self.echoes.get(echo) else {
            return false;
        };
        let draws = record(echo.list.as_ptr());
        if draws {
            echo.draws.store(true, Ordering::Release);
        }
        draws
    }

    /// Records both parts of it, the second into this other open list.
    fn record_depth(&self, draw: &Draw, call: &Call, second: *mut c_void) -> bool {
        let boxes = model_lists::boxes(draw.indices, draw.model.at);
        let Some(place) = self.place_of(draw, call, In::Depth(boxes)) else {
            return false;
        };
        let [guessed, looked, whole] = Room::depth_counts(place.number);
        let game_s = game_s_indices(draw.indices);
        let list = Recorder::of(call.list);
        list.set_indices(&self.corners);
        self.execute(list, call, (place.guess, place.first), guessed);
        list.set_indices(&game_s);

        let list = Recorder::of(second);
        list.set_indices(&self.corners);
        self.execute(list, call, (place.look, place.first_look()), looked);
        list.set_indices(&game_s);
        self.execute_whole(list, draw, call, whole);
        true
    }

    /// Draws what the two looks kept in the place of a draw of the main pass,
    /// then the whole model, which the check turns off where it had room.
    /// Answers whether it did.
    pub(super) fn draw_main(&self, draw: &Draw, call: &Call) -> bool {
        let Some(place) = self.place_of(draw, call, In::Main) else {
            return false;
        };
        let [kept, whole] = self.room.main_counts(place.number);
        let list = Recorder::of(call.list);
        list.set_indices(&self.corners);
        self.execute(list, call, (place.commands(), place.first), kept);
        list.set_indices(&game_s_indices(draw.indices));
        self.execute_whole(list, draw, call, whole);
        true
    }

    /// As for a draw the card counts, by commands that hold nothing but a
    /// draw. The whole model is drawn by the numbers in the entry.
    fn record_depth_alone(&self, one: &One, call: &OneCall, second: *mut c_void) -> bool {
        let boxes = model_lists::boxes(one.indices, one.model.at);
        let Some(place) = self.place_alone(one, call, In::Depth(boxes)) else {
            return false;
        };
        let [guessed, looked, whole] = Room::depth_counts(place.number);
        let game_s = game_s_indices(one.indices);
        let list = Recorder::of(call.list);
        list.set_indices(&self.corners);
        self.execute_plain(list, (place.guess, place.first), guessed);
        list.set_indices(&game_s);

        let list = Recorder::of(second);
        list.set_indices(&self.corners);
        self.execute_plain(list, (place.look, place.first_look()), looked);
        list.set_indices(&game_s);
        let asked = self.depth_table.place(place.number, ASKED_IN_DEPTH);
        self.execute_asked(list, asked, whole);
        true
    }

    /// The same as for a draw of the main pass, for a thing that stands once.
    pub(super) fn draw_main_alone(&self, one: &One, call: &OneCall) -> bool {
        let Some(place) = self.place_alone(one, call, In::Main) else {
            return false;
        };
        let [kept, whole] = self.room.main_counts(place.number);
        let list = Recorder::of(call.list);
        list.set_indices(&self.corners);
        self.execute_plain(list, (place.commands(), place.first), kept);
        list.set_indices(&game_s_indices(one.indices));
        let asked = self.main_table.place(place.number, ASKED_IN_MAIN);
        self.execute_asked(list, asked, whole);
        true
    }

    /// The place in the lists of a thing that stands once, about to reach
    /// Direct3D.
    fn place_alone(&self, one: &One, call: &OneCall, pass: In) -> Option<Place> {
        (call.each_eye == self.view.both_eyes)
            .then(|| self.take_alone(one, pass))
            .flatten()
    }

    /// Has the check look at the triangles of a thing that stands once. Each
    /// of its pieces has a command in each of the looks, so it always has the
    /// ones it needs.
    pub(crate) fn take_alone(&self, one: &One, pass: In) -> Option<Place> {
        let pieces = pieces_of(one, if self.view.both_eyes { 2 } else { 1 })?;
        if !self.reaches_values(one.values) {
            return None;
        }
        let In::Depth(boxes) = pass else {
            let place = self.shares.take(false, [pieces; 2], self.room)?;
            self.main_table
                .write(place.number, main_entry_alone(one, place));
            return Some(place);
        };
        // the notes come first, since a draw that has a number needs its entry
        let first_piece = self.shares.take_pieces(pieces, self.room)?;
        let place = self.shares.take(true, [pieces; 2], self.room)?;
        let entry = depth_entry_alone(one, place, first_piece);
        self.write_depth(place.number, entry, boxes);
        let (vertices, indices) = (one.model.at, one.indices.at);
        self.note(place.number, 0, (vertices, indices, pieces));
        Some(place)
    }

    /// Writes the entry of a draw of the depth passes, with its boxes where it
    /// has any.
    fn write_depth(&self, number: u32, entry: DepthEntry, boxes: Option<u32>) {
        self.boxed
            .fetch_add(u32::from(boxes.is_some()), Ordering::Relaxed);
        let boxes = boxes.unwrap_or_default();
        self.depth_table
            .write(number, DepthEntry { boxes, ..entry });
    }

    /// How many of those have boxes.
    pub(super) fn boxed(&self) -> u32 {
        self.boxed.load(Ordering::Relaxed)
    }

    /// Keeps for a draw of the depth passes which model it draws and what the
    /// processor hands out for it.
    fn note(&self, number: u32, model: u64, (vertices, indices, pieces): (u64, u64, u32)) {
        let number = number as usize;
        if let (Some(own), Some(alone)) = (self.models.get(number), self.alone.get(number)) {
            own.store(model, Ordering::Release);
            alone.vertices.store(vertices, Ordering::Release);
            alone.indices.store(indices, Ordering::Release);
            alone.pieces.store(pieces, Ordering::Release);
        }
    }

    /// Whether the shaders can read the own values that lie here together with
    /// those of the first thing.
    fn reaches_values(&self, values: u64) -> bool {
        let (order, other) = (Ordering::AcqRel, Ordering::Acquire);
        let first = self.first_values.compare_exchange(0, values, order, other);
        let reaches = match first {
            Ok(_) => true,
            Err(first) => first.abs_diff(values) < VALUES_REACH,
        };
        if reaches {
            self.lowest_values.fetch_min(values, order);
        }
        reaches
    }

    /// The lowest address of the own values, where there are any, how many
    /// pieces have a place for their notes and how many are handed out.
    pub(super) fn alone(&self) -> (Option<u64>, [u32; 2]) {
        let lowest = self.lowest_values.load(Ordering::Acquire);
        let handed_out = self.alone_work().map(|work| work.pieces).sum();
        let pieces = [self.shares.pieces(), handed_out];
        ((lowest != u64::MAX).then_some(lowest), pieces)
    }

    /// What the processor hands out for the things that stand once.
    pub(super) fn alone_work(&self) -> impl Iterator<Item = AloneWork> {
        let [draws, _] = self.draws();
        let own = self.alone.iter().zip(0..draws);
        own.filter_map(|(alone, number)| {
            let pieces = alone.pieces.load(Ordering::Acquire);
            (pieces != 0).then(|| AloneWork {
                number,
                vertices: alone.vertices.load(Ordering::Acquire),
                indices: alone.indices.load(Ordering::Acquire),
                pieces,
            })
        })
    }

    /// The place in the lists of a draw about to reach Direct3D. Where both
    /// eyes are drawn at once the shaders count on two of each thing, so a
    /// draw with one of each stays the game's.
    fn place_of(&self, draw: &Draw, call: &Call, pass: In) -> Option<Place> {
        (call.each_eye == self.view.both_eyes)
            .then(|| self.take(draw, call.commands, pass))
            .flatten()
    }

    /// Has the check look at the triangles of this draw, whose commands lie
    /// in this buffer. Answers its place in the lists, or none where it does
    /// not.
    pub(crate) fn take(&self, draw: &Draw, commands: *mut c_void, pass: In) -> Option<Place> {
        if !is_checked(draw) || !self.shares_buffers(draw, commands) {
            return None;
        }
        let model = draw.indices.at;
        let [guess, look] = &*self.needs;
        let room = [guess.share(model), look.share(model)];
        let is_depth = matches!(pass, In::Depth(_));
        let place = self.shares.take(is_depth, room, self.room)?;
        match pass {
            In::Depth(boxes) => {
                let entry = depth_entry(draw, self.tables, place)?;
                self.write_depth(place.number, entry, boxes);
                self.note(place.number, model, (0, 0, 0));
            }
            In::Main => self
                .main_table
                .write(place.number, main_entry(draw, place)?),
        }
        Some(place)
    }

    /// Whether the draw's commands and its list of things lie where those of
    /// the first one do.
    fn shares_buffers(&self, draw: &Draw, commands: *mut c_void) -> bool {
        let (order, other) = (Ordering::AcqRel, Ordering::Acquire);
        let none = ptr::null_mut();
        let first = self.commands.compare_exchange(none, commands, order, other);
        let same = first.map_or_else(|held| held == commands, |_| true);
        let things = draw.things.at;
        let first = self.things.compare_exchange(0, things, order, other);
        same && first.map_or_else(|held| held == things, |_| true)
    }

    /// The buffer of commands, and the card's address of the list of things.
    /// Both are null in a frame that draws nothing that stands in many places.
    pub(super) fn buffers(&self) -> (*mut c_void, u64) {
        let things = self.things.load(Ordering::Acquire);
        (self.commands.load(Ordering::Acquire), things)
    }

    /// Keeps in mind what each draw's model asked for, out of what the card
    /// counted.
    pub(super) fn learn(&self, counted: &[u32]) {
        let [draws, _] = self.draws();
        let asked = self.room.asked(counted, draws);
        for (model, both) in self.models.iter().zip(asked) {
            let model = model.load(Ordering::Acquire);
            if model == 0 {
                continue;
            }
            for (needs, &asked) in self.needs.iter().zip(both) {
                needs.learn(model, asked);
            }
        }
    }

    /// Runs the commands of a draw's own from this place on, as many as are
    /// counted there.
    fn execute(&self, list: Recorder, call: &Call, (most, first): (u32, u32), count: u64) {
        let own = u64::from(first) * u64::from(COMMAND_BYTES);
        let counts = self.counts.as_ptr();
        list.execute(
            call.signature,
            most,
            (self.drawn.as_ptr(), own),
            (counts, count),
        );
    }

    /// Runs the game's own command where the check counted it.
    fn execute_whole(&self, list: Recorder, draw: &Draw, call: &Call, count: u64) {
        list.execute(
            call.signature,
            1,
            (call.commands, draw.at),
            (self.counts.as_ptr(), count),
        );
    }

    /// Runs commands of a thing that stands once, as many as are counted
    /// there.
    fn execute_plain(&self, list: Recorder, (most, first): (u32, u32), count: u64) {
        let own = u64::from(first) * u64::from(COMMAND_BYTES) + DRAW_AT;
        let counts = (self.counts.as_ptr(), count);
        list.execute(
            self.plain.as_ptr(),
            most,
            (self.drawn.as_ptr(), own),
            counts,
        );
    }

    /// Draws the whole of one by the numbers that stand here, where the check
    /// counted it.
    fn execute_asked(&self, list: Recorder, asked: (*mut c_void, u64), count: u64) {
        let counts = (self.counts.as_ptr(), count);
        list.execute(self.plain.as_ptr(), 1, asked, counts);
    }

    /// How many commands its draws had set aside or were refused.
    pub(super) fn commands(&self) -> u32 {
        self.shares.commands()
    }

    /// How many draws of the depth passes and of the main one have an entry.
    pub(super) fn draws(&self) -> [u32; 2] {
        self.shares.draws(self.room)
    }
}

fn game_s_indices(own: Indices) -> D3d12IndexBufferView {
    D3d12IndexBufferView {
        at: own.at,
        bytes: own.bytes,
        format: own.format,
    }
}

#[cfg(test)]
mod tests;
