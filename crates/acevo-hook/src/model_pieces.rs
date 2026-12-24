//! The vertex and index buffers of the game's models, at each known build's
//! own spots. The game makes each a buffer of the card's own, which takes
//! whole slots of 64 KB. Here a feature may give a small one a place inside a
//! larger buffer instead, its block, which the game makes for it.
//!
//! The game keeps an object for each buffer, and so it does for a piece. The
//! piece's object holds the block's buffer, a mark, its address on the card
//! and its place. The game asks for that address, tells its loads where the
//! data goes and frees the object in one function or two each, and there the
//! mod answers for a piece. Any other use of the object goes on as before.

mod stub;

use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::ptr::{self, NonNull};
use std::sync::OnceLock;

use acevo_sys::d3d12::ID3d12ResourceVtbl;
use acevo_sys::game::{self, ModelPieces, layout};

use crate::gpu_timer::com::{Owned, vtbl};
use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, overwrite, redirect_call};

/// The flags of a buffer the card only reads.
const ONLY_READ: u32 = 0;

/// The heap an object names before it has memory of its own, which the game
/// counts nothing for.
const NO_HEAP: u32 = 2;

/// The object the game keeps for a buffer.
#[repr(C)]
struct Buffer {
    renderer: *const c_void,
    /// The game's own allocation, none for a piece.
    memory: *mut c_void,
    /// The card's buffer, an `ID3D12Resource`, the block's for a piece.
    resource: *mut c_void,
    /// Where a program writes the buffer, where it can. For a piece the mark
    /// and its address on the card.
    address: u64,
    kind: u32,
    heap: u32,
    /// The bytes the game counts for it, which it takes off as it frees it.
    counted: u64,
    /// Set as the game names the buffer.
    named: u32,
    /// Bytes the game leaves alone, a piece's place in its block.
    at: u32,
}

const _: () = assert!(size_of::<Buffer>() == layout::BUFFER_BYTES);
const _: () = assert!(std::mem::offset_of!(Buffer, resource) == layout::BUFFER_RESOURCE);

/// The game's own making of a buffer. It may throw, and an exception of its
/// own passes through the mod's frame to the game's handler.
type Make = unsafe extern "system-unwind" fn(
    renderer: *const c_void,
    bytes: u64,
    state: u32,
    kind: u32,
    heap: *const c_void,
    flags: u32,
    seventh: u32,
    eighth: *const usize,
) -> *mut Buffer;

type Free = unsafe extern "system-unwind" fn(buffer: *mut Buffer);
type New = unsafe extern "system-unwind" fn(bytes: usize) -> *mut Buffer;
type Delete = unsafe extern "system-unwind" fn(buffer: *mut Buffer, bytes: usize);

/// What the pieces of one block have in common, the renderer they are drawn
/// by and the kind the game counts them as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Home {
    pub renderer: usize,
    pub kind: u32,
}

/// A buffer the game made for pieces to share.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    /// The game's object for it, as an address.
    buffer: usize,
    memory: Memory,
    /// Its address on the card.
    address: u64,
}

/// The card's own buffer behind a block, by which a freed piece names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory(usize);

/// A place in a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place<B> {
    pub block: B,
    pub at: u32,
}

/// Where a new piece goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found<B> {
    Place(Place<B>),
    /// Into a new block of this many bytes.
    NoRoom {
        block_bytes: u64,
    },
    /// Into a buffer of its own, as the game has it.
    Own,
}

/// What a feature does with each piece, on whichever of the game's threads
/// makes or frees it.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// A place for a new piece of so many bytes, which is taken with it.
    pub find: fn(Home, u64) -> Found<Block>,
    /// Takes in a new block and a place in it for the piece it was made for.
    /// Where it answers none the block goes back to the game.
    pub add: fn(Home, u64, Block) -> Option<Place<Block>>,
    /// The piece at this place has gone. Answers its block where no other
    /// piece is left in it, which then goes back to the game.
    pub gone: fn(Memory, u32) -> Option<Block>,
}

struct Installed {
    make: Make,
    free: Free,
    new: New,
    delete: Delete,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Why the pieces are left as the game has them.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} makes the buffers of its models")]
    NotOnThisBuild(&'static str),
    #[error("the models' pieces are already shared")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

impl Block {
    /// The block behind an object the game just made, where it has memory.
    ///
    /// # Safety
    ///
    /// `buffer` is null or an object of the game's own that nothing else
    /// holds yet.
    unsafe fn of(buffer: *mut Buffer) -> Option<Block> {
        let object = NonNull::new(buffer)?;
        // SAFETY: the caller answers for the object, whose layout the bytes checked at the install name.
        let resource = NonNull::new(unsafe { (*object.as_ptr()).resource })?;
        // SAFETY: the object holds a live ID3D12Resource.
        let table = unsafe { vtbl::<ID3d12ResourceVtbl>(resource.as_ptr()) };
        // SAFETY: as above, a method that only answers.
        let address = unsafe { (table.get_gpu_virtual_address)(resource.as_ptr()) };
        Some(Block {
            buffer: buffer.expose_provenance(),
            memory: Memory(resource.as_ptr().expose_provenance()),
            address,
        })
    }

    pub fn memory(&self) -> Memory {
        self.memory
    }
}

impl Place<Block> {
    /// The object of the piece that lies here, which holds the block's
    /// buffer as the game's own objects hold theirs.
    fn object(self, renderer: *const c_void) -> Buffer {
        let resource = ptr::with_exposed_provenance_mut::<c_void>(self.block.memory.0);
        if let Some(resource) = NonNull::new(resource) {
            // the game's freeing gives this reference back
            let _held = ManuallyDrop::new(Owned::add_ref(resource));
        }
        Buffer {
            renderer,
            memory: ptr::null_mut(),
            resource,
            address: self.block.address.wrapping_add(u64::from(self.at)) | stub::SHARES,
            kind: 0,
            heap: NO_HEAP,
            counted: 0,
            named: 0,
            at: self.at,
        }
    }
}

/// Checks the build and every byte, then has `policy` place each piece.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let pieces = build
        .model_pieces
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    check(image, pieces)?;
    let [vertices, indices] = &pieces.make;
    let first = *pieces
        .free_bytes
        .first_chunk::<5>()
        .ok_or(PatchError::OutOfReach)?;
    let at = |rva: usize| image.address(rva).ok_or(PatchError::OutOfReach);
    let ours: Free = on_free;
    let rest = pieces
        .free
        .checked_add(pieces.free_first)
        .ok_or(PatchError::OutOfReach)?;
    let free = cave(image, &stub::free(ours as usize, first, at(rest)?))?;
    let installed = Installed {
        // SAFETY: the thunk goes to the game's function that makes a buffer, and the bytes checked at its calls show its arguments.
        make: unsafe { std::mem::transmute::<usize, Make>(at(vertices.thunk)?) },
        // SAFETY: the stub's second way in runs the game's own freeing, whose one argument is the object.
        free: unsafe { std::mem::transmute::<usize, Free>(free + stub::OWN_FREE_AT) },
        // SAFETY: the thunk goes to the game's function that hands out memory, called with a size alone.
        new: unsafe { std::mem::transmute::<usize, New>(at(pieces.new.thunk)?) },
        // SAFETY: the thunk goes to the function that takes such memory back, called with it and its size.
        delete: unsafe { std::mem::transmute::<usize, Delete>(at(pieces.delete_thunk)?) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    // the makings go last, so no piece is there before all else knows them
    jump_to(image, pieces.free, first, free)?;
    let address = cave(image, &stub::address(&pieces.address_bytes))?;
    let entry = *pieces
        .address_bytes
        .first_chunk::<5>()
        .ok_or(PatchError::OutOfReach)?;
    jump_to(image, pieces.address, entry, address)?;
    for ((site, own), taken) in pieces
        .fill
        .iter()
        .zip(&pieces.fill_bytes)
        .zip(&pieces.filled_bytes)
    {
        fill(image, *site, own, *taken)?;
    }
    let ours: Make = on_make;
    let make = cave(image, &stub::make(ours as usize))?;
    for spot in [vertices, indices] {
        let call = spot
            .run
            .checked_add(spot.call_at)
            .ok_or(PatchError::OutOfReach)?;
        redirect_call(image, call, spot.thunk, make)?;
    }
    Ok(())
}

fn check(image: Image, pieces: &ModelPieces) -> Result<(), PatchError> {
    let [vertices, indices] = &pieces.make;
    let mut runs: Vec<(usize, &[u8])> = vec![
        (vertices.run, vertices.bytes),
        (indices.run, indices.bytes),
        (pieces.address, &pieces.address_bytes),
        (pieces.free, &pieces.free_bytes),
        (pieces.new.run, pieces.new.bytes),
        (pieces.delete, &pieces.delete_bytes),
    ];
    runs.extend(pieces.filling.map(|at| (at, &pieces.filling_bytes[..])));
    runs.extend(pieces.fill.into_iter().zip(&pieces.fill_bytes).map(by_run));
    runs.extend(
        pieces
            .filled
            .into_iter()
            .zip(&pieces.filled_bytes)
            .map(by_run),
    );
    image.check(&runs)
}

fn by_run<const N: usize>((at, bytes): (usize, &[u8; N])) -> (usize, &[u8]) {
    (at, bytes)
}

/// Puts `code` within reach of the exe.
fn cave(image: Image, code: &[u8]) -> Result<usize, PatchError> {
    let cave = Cave::reserve(image, code.len())?;
    cave.fill(code)?;
    Ok(cave.address())
}

/// Has the function at `rva`, which starts with `own`, go to `target`.
fn jump_to(image: Image, rva: usize, own: [u8; 5], target: usize) -> Result<(), PatchError> {
    const JUMP: u8 = 0xE9;
    let site = image.address(rva).ok_or(PatchError::OutOfReach)?;
    let [_, d0, d1, d2, d3] = code::call(site, target).ok_or(PatchError::OutOfReach)?;
    overwrite(image, rva, &own, &[JUMP, d0, d1, d2, d3])
}

/// Puts a call to a filling stub in the place of the instruction at `rva`
/// that loads where the data goes, which is two bytes longer.
fn fill(image: Image, rva: usize, own: &[u8; 10], taken: [u8; 8]) -> Result<(), PatchError> {
    let differ = PatchError::BytesDiffer { rva };
    let (Some(load), Some(buffer)) = (own.first_chunk::<7>(), taken.first_chunk::<4>()) else {
        return Err(differ);
    };
    let target = cave(image, &stub::fill(*load, *buffer))?;
    let site = image.address(rva).ok_or(PatchError::OutOfReach)?;
    let call = code::call(site, target).ok_or(PatchError::OutOfReach)?;
    let two_byte_nop = [0x66, 0x90];
    overwrite(image, rva, load, &[&call[..], &two_byte_nop].concat())
}

/// The game is about to make a vertex or an index buffer. The stub puts what
/// it is filled through in the place of the last argument.
unsafe extern "system-unwind" fn on_make(
    renderer: *const c_void,
    bytes: u64,
    state: u32,
    kind: u32,
    heap: *const c_void,
    flags: u32,
    seventh: u32,
    filling: *const usize,
) -> *mut Buffer {
    let Some(installed) = INSTALLED.get() else {
        return ptr::null_mut();
    };
    let make = |bytes| {
        let zero = ptr::null();
        // SAFETY: the game's own function with the arguments the game passed, the last one zero again. A block's size is the only other one.
        unsafe { (installed.make)(renderer, bytes, state, kind, heap, flags, seventh, zero) }
    };
    // SAFETY: the object is the caller's own argument, and it reads the same word right after this call.
    let commands = unsafe { filling.wrapping_add(1).read() };
    // a list of commands would fill the block from its start, past the loads
    if flags != ONLY_READ || commands != 0 {
        return make(bytes);
    }
    let home = Home {
        renderer: renderer.addr(),
        kind,
    };
    let place = match guard(Found::Own, || (installed.policy.find)(home, bytes)) {
        Found::Own => None,
        Found::Place(place) => Some(place),
        Found::NoRoom { block_bytes } => {
            let buffer = make(block_bytes);
            // SAFETY: the game's own function just made it for the mod.
            let block = unsafe { Block::of(buffer) };
            let place =
                block.and_then(|block| guard(None, || (installed.policy.add)(home, bytes, block)));
            if place.is_none() && !buffer.is_null() {
                // SAFETY: nothing took the block in, so this is the only hold on it.
                unsafe { give_back(installed, buffer) };
            }
            place
        }
    };
    let Some(place) = place else {
        return make(bytes);
    };
    // SAFETY: the game's own function with the size it passes itself. Out of memory it throws and answers nothing.
    let object = unsafe { (installed.new)(layout::BUFFER_BYTES) };
    // SAFETY: fresh memory of the object's size, aligned for any object.
    unsafe { object.write(place.object(renderer)) };
    object
}

/// The game is freeing a piece. Its loads and frames are done with it by
/// then, as they are with any buffer it frees.
unsafe extern "system-unwind" fn on_free(piece: *mut Buffer) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    // SAFETY: the game hands over its own live object, which the stub found marked as the mod's.
    let memory = Memory(unsafe { (*piece).resource }.addr());
    // SAFETY: as above.
    let at = unsafe { (*piece).at };
    // SAFETY: the game's own freeing with its own argument. It gives back the piece's hold on the block's buffer and clears the mark.
    unsafe { (installed.free)(piece) };
    if let Some(block) = guard(None, || (installed.policy.gone)(memory, at)) {
        let buffer = ptr::with_exposed_provenance_mut(block.buffer);
        // SAFETY: the feature let go of the block with its last piece, so nothing else names it.
        unsafe { give_back(installed, buffer) };
    }
}

/// Frees a block and its object, as the game does with a buffer.
///
/// # Safety
///
/// `buffer` is an object the game made, and nothing uses it after.
unsafe fn give_back(installed: &Installed, buffer: *mut Buffer) {
    // SAFETY: the caller answers for the object.
    unsafe { (installed.free)(buffer) };
    // SAFETY: as above, with the size it was made at.
    unsafe { (installed.delete)(buffer, layout::BUFFER_BYTES) };
}

#[cfg(test)]
mod tests;
