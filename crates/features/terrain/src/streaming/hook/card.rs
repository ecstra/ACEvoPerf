//! The mod's own memory on the graphics card for blocks of the ground's
//! heights. A block is mapped into the game's texture and filled on the
//! queue the game draws with, between two of its frames. So a frame before
//! still reads what was there, and the next one finds the block whole.

use std::ffi::c_void;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::ptr::NonNull;

use engine::com::{self, Owned, vtbl};
use engine::sys::d3d12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_RESOURCE_DIMENSION_TEXTURE2D,
    D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST,
    D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE,
    D3D12_TILE_COPY_FLAG_LINEAR_BUFFER_TO_SWIZZLED_TILED_RESOURCE, D3D12_TILE_MAPPING_FLAG_NONE,
    D3D12_TILE_RANGE_FLAG_NONE, D3d12ResourceDesc, D3d12TileRegionSize,
    D3d12TiledResourceCoordinate, D3d12TransitionBarrier, DXGI_FORMAT_R16G16_UINT,
    DXGI_FORMAT_R32_UINT, ID3d12CommandQueueVtbl, ID3d12GraphicsCommandListVtbl,
};

/// The bytes of a block, 128 by 128 texels of four bytes each, and what the
/// card maps memory in.
pub const BLOCK_BYTES: usize = 0x1_0000;
const BLOCK_TEXELS: u32 = 128;

/// The blocks filled between two frames at most, half a megabyte.
pub const BATCH: usize = 8;

/// How many frames' fills may be with the card at once.
const TURNS: usize = 4;

/// The size of a square's heights and the levels they have.
const SIDE: u32 = 4352;
const LEVELS: u16 = 8;

/// The format of the heights, one number of 32 bits, or the one of as many
/// bits they are made in where the graphics driver places that one quicker.
const FORMATS: [u32; 2] = [DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R16G16_UINT];

const ONE_BLOCK: D3d12TileRegionSize = D3d12TileRegionSize {
    tiles: 1,
    use_box: 0,
    width: 0,
    height: 0,
    depth: 0,
};

/// Why blocks did not get on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CardError {
    #[error("Direct3D failed at {0}")]
    Failed(&'static str),
    #[error("the graphics card still works on the ground's blocks before")]
    Busy,
    #[error("a block of the ground does not fit where it should go")]
    Misplaced,
}

/// The card's own texture of a square's heights, held so it stays alive.
pub struct Heights(Owned);

impl Heights {
    /// Holds the live texture at `resource`, where it is laid out as a
    /// square's heights are.
    pub(super) fn hold(resource: NonNull<c_void>) -> Option<Heights> {
        let held = Owned::add_ref(resource);
        is_a_square_s(&com::description(held.as_ptr())).then_some(Heights(held))
    }

    /// Whether this is the texture at `resource`.
    pub(super) fn are_at(&self, resource: Option<NonNull<c_void>>) -> bool {
        resource.is_some_and(|resource| resource.as_ptr() == self.as_ptr())
    }

    fn as_ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }
}

/// Whether a texture described like this is a square's heights.
fn is_a_square_s(desc: &D3d12ResourceDesc) -> bool {
    desc.dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && desc.layout == D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE
        && FORMATS.contains(&desc.format)
        && desc.width == u64::from(SIDE)
        && desc.height == SIDE
        && desc.mip_levels == LEVELS
}

impl Clone for Heights {
    fn clone(&self) -> Heights {
        Heights(self.0.clone())
    }
}

impl PartialEq for Heights {
    fn eq(&self, other: &Heights) -> bool {
        self.as_ptr() == other.as_ptr()
    }
}

impl Eq for Heights {}

impl Hash for Heights {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_ptr().hash(state);
    }
}

impl fmt::Debug for Heights {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "Heights({:p})", self.as_ptr())
    }
}

/// The queue the game draws with, for as long as the game's call lasts.
#[derive(Clone, Copy)]
pub struct Queue<'a> {
    queue: NonNull<c_void>,
    call: PhantomData<&'a ()>,
}

impl Queue<'_> {
    /// The live command queue at `queue`, where it is one that draws.
    pub(super) fn of(queue: *mut c_void) -> Option<Self> {
        let queue = NonNull::new(queue)?;
        let draws = com::queue_desc(queue.as_ptr()).kind == D3D12_COMMAND_LIST_TYPE_DIRECT;
        draws.then_some(Queue {
            queue,
            call: PhantomData,
        })
    }

    fn as_ptr(&self) -> *mut c_void {
        self.queue.as_ptr()
    }
}

/// One block to put on the card.
#[derive(Clone, Copy, Debug)]
pub struct Fill<'a> {
    pub heights: &'a Heights,
    pub level: u8,
    /// The block's place in its level.
    pub x: u32,
    pub z: u32,
    /// The place in the mod's memory it goes to.
    pub place: u32,
    /// Its bytes, row by row.
    pub bytes: &'a [u8],
}

impl Fill<'_> {
    fn is_sound(&self, places: u32) -> bool {
        let across = SIDE
            .checked_shr(u32::from(self.level))
            .unwrap_or_default()
            .div_ceil(BLOCK_TEXELS);
        u16::from(self.level) < LEVELS
            && self.x < across
            && self.z < across
            && self.place < places
            && self.bytes.len() == BLOCK_BYTES
    }

    fn coordinate(&self) -> D3d12TiledResourceCoordinate {
        D3d12TiledResourceCoordinate {
            x: self.x,
            y: self.z,
            z: 0,
            subresource: u32::from(self.level),
        }
    }
}

/// What one frame's fills need until the card is done with them.
struct Turn {
    allocator: Owned,
    /// Where its part of the upload memory starts.
    start: usize,
    /// What the fence reads once the card is done.
    done_at: u64,
    /// The textures it fills.
    fills: Vec<Heights>,
}

/// The memory the processor writes blocks to and the card copies them from.
struct Upload {
    object: Owned,
    data: NonNull<u8>,
    bytes: usize,
}

// SAFETY: the memory is mapped for good and belongs to the object beside it, which is free threaded, and only the one who holds the card writes it.
unsafe impl Send for Upload {}

impl Upload {
    fn new(device: *mut c_void, bytes: usize) -> Option<Upload> {
        let object = com::create_upload(device, u64::try_from(bytes).ok()?)?;
        let data = com::map(object.as_ptr(), 0)?.cast();
        Some(Upload {
            object,
            data,
            bytes,
        })
    }

    /// Writes a block `at` bytes in, where it fits.
    fn write(&mut self, at: usize, block: &[u8]) -> bool {
        let fits = at
            .checked_add(block.len())
            .is_some_and(|end| end <= self.bytes);
        if fits {
            // SAFETY: the offset lies inside the mapping, as checked.
            let to = unsafe { self.data.add(at) };
            // SAFETY: the block ends inside the mapping, as checked, the card is done with this part, and the two cannot overlap.
            unsafe { to.copy_from_nonoverlapping(NonNull::from(block).cast(), block.len()) };
        }
        fits
    }
}

/// The mod's memory for the ground on one graphics card.
pub struct Card {
    /// The queue's address, only ever compared.
    queue: usize,
    places: u32,
    memory: Owned,
    upload: Upload,
    /// The turn that comes next first.
    turns: Vec<Turn>,
    list: Owned,
    fence: Owned,
    asked: u64,
}

impl Card {
    /// Memory for `places` blocks on the card `queue` belongs to.
    pub fn new(queue: &Queue<'_>, places: u32) -> Result<Card, CardError> {
        let device =
            com::device_of(queue.as_ptr()).ok_or(CardError::Failed("getting the device"))?;
        let device = device.as_ptr();
        let bytes = u64::from(places) * BLOCK_BYTES as u64;
        let memory =
            com::create_texture_memory(device, bytes).ok_or(CardError::Failed("CreateHeap"))?;
        let turn = BATCH * BLOCK_BYTES;
        let upload =
            Upload::new(device, TURNS * turn).ok_or(CardError::Failed("the upload memory"))?;
        let turns = (0..TURNS)
            .map(|number| {
                Some(Turn {
                    allocator: com::create_allocator(device, D3D12_COMMAND_LIST_TYPE_DIRECT)?,
                    start: number * turn,
                    done_at: 0,
                    fills: Vec::new(),
                })
            })
            .collect::<Option<Vec<Turn>>>()
            .ok_or(CardError::Failed("CreateCommandAllocator"))?;
        let list = turns
            .first()
            .and_then(|turn| {
                com::create_list(
                    device,
                    D3D12_COMMAND_LIST_TYPE_DIRECT,
                    turn.allocator.as_ptr(),
                )
            })
            .ok_or(CardError::Failed("CreateCommandList"))?;
        let fence = com::create_fence(device).ok_or(CardError::Failed("CreateFence"))?;
        Ok(Card {
            queue: queue.as_ptr().addr(),
            places,
            memory,
            upload,
            turns,
            list,
            fence,
            asked: 0,
        })
    }

    /// Whether this is the card the game draws with now.
    pub fn serves(&self, queue: &Queue<'_>) -> bool {
        self.queue == queue.as_ptr().addr()
    }

    /// Whether the card is done with every block.
    pub fn is_done(&self) -> bool {
        com::completed(self.fence.as_ptr()) >= self.asked
    }

    /// How many blocks can be filled now. Lets go of the textures of fills
    /// the card is done with.
    pub fn room(&mut self) -> usize {
        let done = com::completed(self.fence.as_ptr());
        for turn in &mut self.turns {
            if turn.done_at <= done {
                turn.fills.clear();
            }
        }
        match self.turns.first() {
            Some(turn) if turn.done_at <= done => BATCH,
            _ => 0,
        }
    }

    /// Maps and fills these blocks after everything the game has asked of
    /// `queue` so far and before all that comes next.
    pub fn fill(&mut self, queue: &Queue<'_>, fills: &[Fill<'_>]) -> Result<(), CardError> {
        let sound = fills.iter().all(|fill| fill.is_sound(self.places));
        if fills.len() > BATCH || !sound || !self.serves(queue) {
            return Err(CardError::Misplaced);
        }
        let done = com::completed(self.fence.as_ptr());
        let turn = self
            .turns
            .first_mut()
            .filter(|turn| turn.done_at <= done)
            .ok_or(CardError::Busy)?;
        if fills.is_empty() {
            return Ok(());
        }
        let starts = (turn.start..).step_by(BLOCK_BYTES);
        for (start, fill) in starts.clone().zip(fills) {
            if !self.upload.write(start, fill.bytes) {
                return Err(CardError::Misplaced);
            }
        }
        if !com::reset_allocator(turn.allocator.as_ptr()) {
            return Err(CardError::Failed("resetting the allocator"));
        }
        let list = self.list.as_ptr();
        if !com::reopen(list, turn.allocator.as_ptr()) {
            return Err(CardError::Failed("Reset"));
        }
        record(list, self.upload.object.as_ptr(), starts.zip(fills));
        if !com::close(list) {
            return Err(CardError::Failed("Close"));
        }

        turn.fills.clear();
        for fill in fills {
            if !turn.fills.contains(fill.heights) {
                turn.fills.push(fill.heights.clone());
                let of_it = fills.iter().filter(|other| other.heights == fill.heights);
                map(queue, self.memory.as_ptr(), fill.heights, of_it);
            }
        }
        // SAFETY: the queue is a live ID3D12CommandQueue.
        let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue.as_ptr()) };
        // SAFETY: one closed list of the queue's own device and kind, in an array that outlives the call.
        unsafe { (table.execute_command_lists)(queue.as_ptr(), 1, &raw const list) };
        self.asked = self.asked.saturating_add(1);
        turn.done_at = self.asked;
        self.turns.rotate_left(1);
        if com::signal(queue.as_ptr(), self.fence.as_ptr(), self.asked) {
            Ok(())
        } else {
            Err(CardError::Failed("Signal"))
        }
    }
}

/// Records the copies of these blocks, each from its place in the upload
/// memory, into a list that is open.
fn record<'a>(
    list: *mut c_void,
    upload: *mut c_void,
    fills: impl Iterator<Item = (usize, &'a Fill<'a>)> + Clone,
) {
    let levels = levels_of(fills.clone().map(|(_, fill)| fill));
    let change = |before: i32, after: i32| {
        let barriers: Vec<D3d12TransitionBarrier> = levels
            .iter()
            .map(|&(resource, subresource)| D3d12TransitionBarrier {
                kind: 0,
                flags: 0,
                resource,
                subresource,
                before,
                after,
            })
            .collect();
        let count = u32::try_from(barriers.len()).unwrap_or_default();
        // SAFETY: the list is a live ID3D12GraphicsCommandList.
        let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
        // SAFETY: plain transitions of live textures' levels out of the state they are in, in an array of this length that outlives the call.
        unsafe { (table.resource_barrier)(list, count, barriers.as_ptr()) };
    };
    // the game leaves these textures in the common state and writes no barrier for them
    change(D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST);
    // SAFETY: the list is a live ID3D12GraphicsCommandList.
    let table = unsafe { vtbl::<ID3d12GraphicsCommandListVtbl>(list) };
    for (start, fill) in fills {
        let at = fill.coordinate();
        // SAFETY: the block lies inside its texture and its bytes inside the upload memory, both checked before, and the coordinate and size outlive the call.
        unsafe {
            (table.copy_tiles)(
                list,
                fill.heights.as_ptr(),
                &raw const at,
                &ONE_BLOCK,
                upload,
                start as u64,
                D3D12_TILE_COPY_FLAG_LINEAR_BUFFER_TO_SWIZZLED_TILED_RESOURCE,
            );
        }
    }
    change(D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COMMON);
}

/// The textures and levels these blocks go into, each once.
fn levels_of<'a>(fills: impl Iterator<Item = &'a Fill<'a>>) -> Vec<(*mut c_void, u32)> {
    let mut levels = Vec::new();
    for fill in fills {
        let level = (fill.heights.as_ptr(), u32::from(fill.level));
        if !levels.contains(&level) {
            levels.push(level);
        }
    }
    levels
}

/// Has the queue map each of these blocks of `heights` to its place in the
/// mod's memory.
fn map<'a>(
    queue: &Queue<'_>,
    memory: *mut c_void,
    heights: &Heights,
    fills: impl Iterator<Item = &'a Fill<'a>> + Clone,
) {
    let places: Vec<u32> = fills.clone().map(|fill| fill.place).collect();
    let blocks: Vec<D3d12TiledResourceCoordinate> = fills.map(Fill::coordinate).collect();
    let sizes = vec![ONE_BLOCK; blocks.len()];
    let flags = vec![D3D12_TILE_RANGE_FLAG_NONE; blocks.len()];
    let ones = vec![1_u32; blocks.len()];
    let count = u32::try_from(blocks.len()).unwrap_or_default();
    // SAFETY: the queue is a live ID3D12CommandQueue.
    let table = unsafe { vtbl::<ID3d12CommandQueueVtbl>(queue.as_ptr()) };
    // SAFETY: every array has this many entries and outlives the call, each block lies inside the live texture and each place inside the memory, as checked before.
    unsafe {
        (table.update_tile_mappings)(
            queue.as_ptr(),
            heights.as_ptr(),
            count,
            blocks.as_ptr(),
            sizes.as_ptr(),
            memory,
            count,
            flags.as_ptr(),
            places.as_ptr(),
            ones.as_ptr(),
            D3D12_TILE_MAPPING_FLAG_NONE,
        );
    }
}

#[cfg(test)]
pub(super) mod tests;
