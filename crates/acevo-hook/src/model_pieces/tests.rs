use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

/// Where the made up card has every buffer.
const ADDRESS: u64 = 0x12_3400_0000;
const RENDERER: *const c_void = ptr::without_provenance(0x5000);
const KIND: u32 = 26;
const SKELETON_BYTES: u64 = 128;

/// The references to the made up card's one buffer.
static HOLDS: AtomicU32 = AtomicU32::new(0);
/// What the stand ins for the game's functions did, in their order.
static DONE: Mutex<Vec<String>> = Mutex::new(Vec::new());
static BLOCK: Mutex<Option<Block>> = Mutex::new(None);

extern "system" fn add_ref(_: *mut c_void) -> u32 {
    HOLDS.fetch_add(1, Ordering::SeqCst) + 1
}

extern "system" fn release(_: *mut c_void) -> u32 {
    HOLDS.fetch_sub(1, Ordering::SeqCst) - 1
}

extern "system" fn address(_: *mut c_void) -> u64 {
    ADDRESS
}

/// An `ID3D12Resource` that counts its references and has an address.
fn resource() -> *mut c_void {
    static RESOURCE: OnceLock<usize> = OnceLock::new();
    let table = RESOURCE.get_or_init(|| {
        let mut table = [0_usize; 12];
        table[1] = add_ref as extern "system" fn(*mut c_void) -> u32 as usize;
        table[2] = release as extern "system" fn(*mut c_void) -> u32 as usize;
        table[11] = address as extern "system" fn(*mut c_void) -> u64 as usize;
        Box::leak(Box::new(table)).as_ptr().expose_provenance()
    });
    ptr::from_ref(table).cast_mut().cast()
}

fn done(what: String) {
    DONE.lock().unwrap().push(what);
}

fn taken() -> Vec<String> {
    std::mem::take(&mut *DONE.lock().unwrap())
}

unsafe extern "system-unwind" fn make(
    renderer: *const c_void,
    bytes: u64,
    state: u32,
    kind: u32,
    heap: *const c_void,
    flags: u32,
    seventh: u32,
    eighth: *const usize,
) -> *mut Buffer {
    assert_eq!(
        (renderer, heap),
        (RENDERER, ptr::without_provenance(0x6000))
    );
    let eighth = eighth.addr();
    assert_eq!((state, kind, seventh, eighth), (1, KIND, 0, 0));
    done(format!("made {bytes} with flags {flags}"));
    HOLDS.fetch_add(1, Ordering::SeqCst);
    Box::into_raw(Box::new(Buffer {
        renderer,
        memory: ptr::null_mut(),
        resource: resource(),
        address: 0,
        kind,
        heap: 0,
        counted: bytes,
        named: 0,
        at: 0,
    }))
}

unsafe extern "system-unwind" fn new(bytes: usize) -> *mut Buffer {
    assert_eq!(bytes, 0x38);
    Box::into_raw(Box::<Buffer>::new_uninit()).cast()
}

unsafe extern "system-unwind" fn free(buffer: *mut Buffer) {
    // SAFETY: the tests hand over live objects alone.
    let buffer = unsafe { &mut *buffer };
    done(format!("freed {}", buffer.counted));
    release(buffer.resource);
    buffer.resource = ptr::null_mut();
    buffer.address = 0;
}

unsafe extern "system-unwind" fn delete(buffer: *mut Buffer, bytes: usize) {
    assert_eq!(bytes, 0x38);
    // SAFETY: the object came out of a box above, and nothing holds it after.
    let buffer = unsafe { Box::from_raw(buffer) };
    done(format!("deleted {}", buffer.counted));
}

fn find(home: Home, bytes: u64) -> Found<Block> {
    let expected = Home {
        renderer: 0x5000,
        kind: KIND,
        written: home.written,
    };
    assert_eq!(home, expected);
    // of the pieces the card may write to this feature shares those of 700 and 128 bytes alone
    if home.written != matches!(bytes, 700 | SKELETON_BYTES) {
        return Found::Own;
    }
    match (*BLOCK.lock().unwrap(), bytes) {
        (_, 500) => Found::Own,
        (Some(block), _) => Found::Place(Place { block, at: 256 }),
        (None, _) => Found::NoRoom { block_bytes: 4_096 },
    }
}

/// Takes no block for a piece of 999 bytes.
fn add(_: Home, bytes: u64, block: Block) -> Option<Place<Block>> {
    (bytes != 999).then(|| {
        *BLOCK.lock().unwrap() = Some(block);
        Place { block, at: 0 }
    })
}

fn gone(memory: Memory, at: u32) -> Option<Block> {
    done(format!("gone from {at}"));
    let mut block = BLOCK.lock().unwrap();
    assert_eq!(block.map(|block| block.memory()), Some(memory));
    if at == 256 { block.take() } else { None }
}

/// Has the game make a piece, filled by a load of its own unless `commands`
/// says otherwise.
fn piece(bytes: u64, flags: u32, commands: usize) -> *mut Buffer {
    let filling = [7, commands];
    let heap = ptr::without_provenance(0x6000);
    // SAFETY: what it is filled through lives for the call, and the other arguments only reach the stand ins.
    unsafe { on_make(RENDERER, bytes, 1, KIND, heap, flags, 0, filling.as_ptr()) }
}

fn counted(buffer: *mut Buffer) -> u64 {
    // SAFETY: a live object of the tests' own.
    unsafe { (*buffer).counted }
}

#[test]
#[expect(
    clippy::bool_assert_comparison,
    reason = "an assertion once written stays as it is"
)]
fn a_small_piece_shares_and_its_block_goes_with_the_last() {
    let policy = Policy { find, add, gone };
    let installed = Installed {
        make,
        free,
        new,
        delete,
        policy,
    };
    assert!(INSTALLED.set(installed).is_ok());

    // written by the card, filled by commands, or not to be shared
    for (bytes, flags, commands) in [(100, 4, 0), (100, 0, 9), (500, 0, 0)] {
        assert_eq!(counted(piece(bytes, flags, commands)), bytes);
        assert_eq!(taken(), [format!("made {bytes} with flags {flags}")]);
    }

    // a block nobody took goes back, and the piece gets its own buffer
    assert_eq!(counted(piece(999, 0, 0)), 999);
    let steps = ["made 4096 with flags 0", "freed 4096", "deleted 4096"];
    assert_eq!(taken()[..3], steps);
    HOLDS.store(0, Ordering::SeqCst);
    taken();

    let first = piece(100, 0, 0);
    assert_eq!(taken(), ["made 4096 with flags 0"]);
    let second = piece(300, 0, 0);
    assert_eq!(taken(), [""; 0]);
    for (piece, at) in [(first, 0), (second, 256)] {
        // SAFETY: a live object the mod just wrote.
        let piece = unsafe { &*piece };
        assert_eq!((piece.renderer, piece.resource), (RENDERER, resource()));
        assert_eq!(piece.address, stub::SHARES | (ADDRESS + u64::from(at)));
        assert_eq!(piece.at, at);
        // the game takes nothing off its counts for a piece
        assert_eq!((piece.counted, piece.heap), (0, 2));
        assert!(piece.memory.is_null());
    }
    assert_eq!(HOLDS.load(Ordering::SeqCst), 3);

    // SAFETY: the game frees each piece once.
    unsafe { on_free(first) };
    assert_eq!(taken(), ["freed 0", "gone from 0"]);
    assert_eq!(HOLDS.load(Ordering::SeqCst), 2);
    // SAFETY: as above.
    unsafe { on_free(second) };
    let last = ["freed 0", "gone from 256", "freed 4096", "deleted 4096"];
    assert_eq!(taken(), last);
    assert_eq!(HOLDS.load(Ordering::SeqCst), 0);

    // one the card may write to lies in a block it may write to as well
    let bending = piece(700, 4, 0);
    assert_eq!(taken(), ["made 4096 with flags 4"]);
    assert_eq!(counted(bending), 0);
    assert_eq!(BLOCK.lock().unwrap().take().is_some(), true);
    // with any other mark it stays as the game has it
    for flags in [1, 5, 8] {
        assert_eq!(counted(piece(700, flags, 0)), 700);
        assert_eq!(taken(), [format!("made 700 with flags {flags}")]);
    }

    skeletons_share_and_what_else_comes_their_way_does_not();
}

/// Has the game make what a skeleton is made as.
fn skeleton(bytes: u64, flags: u32, seventh: u32) -> *mut Buffer {
    let heap = ptr::without_provenance(0x6000);
    // SAFETY: the arguments only reach the stand ins.
    unsafe { on_make_skeleton(RENDERER, bytes, 1, KIND, heap, flags, seventh, ptr::null()) }
}

/// The last part of the test above, which alone may set what is installed.
fn skeletons_share_and_what_else_comes_their_way_does_not() {
    let shape = Skeleton {
        bytes: SKELETON_BYTES,
        state: 1,
        kind: KIND,
    };
    // before it is known what a skeleton is, nothing shares
    assert_eq!(counted(skeleton(SKELETON_BYTES, 4, 0)), SKELETON_BYTES);
    assert_eq!(taken(), ["made 128 with flags 4"]);
    assert!(SKELETON.set(shape).is_ok());
    let first = skeleton(SKELETON_BYTES, 4, 0);
    assert_eq!(taken(), ["made 4096 with flags 4"]);
    let second = skeleton(SKELETON_BYTES, 4, 0);
    assert_eq!(taken(), [""; 0]);
    for (skeleton, at) in [(first, 0), (second, 256)] {
        // SAFETY: a live object the mod just wrote.
        let skeleton = unsafe { &*skeleton };
        assert_eq!((skeleton.at, skeleton.counted), (at, 0));
        assert_eq!(skeleton.address, stub::SHARES | (ADDRESS + u64::from(at)));
    }
    // another size or mark is no skeleton
    for (bytes, flags) in [(700, 4), (SKELETON_BYTES, 0), (SKELETON_BYTES, 5)] {
        assert_eq!(counted(skeleton(bytes, flags, 0)), bytes);
        assert_eq!(taken(), [format!("made {bytes} with flags {flags}")]);
    }
}
