//! What a taken draw records into the game's list, told by a stand in for it.
//! The check itself runs in the tests of the crate that has its shaders.

use std::cell::RefCell;

use super::*;
use crate::pass_draws::{Indices, Pass, Vertices};
use crate::software_gpu;

#[derive(Debug, PartialEq)]
enum Told {
    Indices(D3d12IndexBufferView),
    /// The signature, the most commands, their buffer and place, and the
    /// buffer and place of their number.
    Execute(usize, u32, usize, u64, usize, u64),
}

thread_local! {
    static TOLD: RefCell<Vec<Told>> = const { RefCell::new(Vec::new()) };
}

fn told() -> Vec<Told> {
    TOLD.take()
}

unsafe extern "system" fn set_indices(_list: *mut c_void, view: *const D3d12IndexBufferView) {
    // SAFETY: the view outlives the call.
    let view = unsafe { view.read() };
    TOLD.with_borrow_mut(|told| told.push(Told::Indices(view)));
}

unsafe extern "system" fn execute(
    _list: *mut c_void,
    signature: *mut c_void,
    most: u32,
    commands: *mut c_void,
    at: u64,
    counts: *mut c_void,
    count_at: u64,
) {
    let one = Told::Execute(
        signature.addr(),
        most,
        commands.addr(),
        at,
        counts.addr(),
        count_at,
    );
    TOLD.with_borrow_mut(|told| told.push(one));
}

unsafe extern "system" fn unexpected() {
    std::process::abort();
}

const ENTRIES: usize = size_of::<ID3d12GraphicsCommandListVtbl>() / size_of::<usize>();

/// A list that takes no calls but the two a draw needs.
struct List {
    _entries: Box<[usize; ENTRIES]>,
    table: Box<usize>,
}

impl List {
    fn new() -> List {
        let other: unsafe extern "system" fn() = unexpected;
        let mut entries = Box::new([other as usize; ENTRIES]);
        entries[43] = set_indices as *const () as usize;
        entries[59] = execute as *const () as usize;
        let table = Box::new(entries.as_ptr().expose_provenance());
        List {
            _entries: entries,
            table,
        }
    }

    fn as_ptr(&self) -> *mut c_void {
        (&raw const *self.table).cast_mut().cast()
    }
}

/// Objects only ever compared here.
const SIGNATURE: usize = 0x700;
const COMMANDS: usize = 0x800;

fn call(list: &List, commands: usize) -> Call {
    Call {
        list: list.as_ptr(),
        signature: ptr::without_provenance_mut(SIGNATURE),
        commands: ptr::without_provenance_mut(commands),
    }
}

const TREE: Draw = Draw {
    pass: Pass {
        kind: 10,
        picture: [0, 0, 1443, 812],
    },
    indices: Indices {
        at: 0x1000,
        bytes: 1_800,
        format: 57,
    },
    model: Vertices {
        at: 0x2000,
        bytes: 8_800,
        stride: 44,
    },
    things: Vertices {
        at: 0x3000,
        bytes: 800,
        stride: 8,
    },
    at: 640,
    most: 1,
};

const ROOM: Room = Room {
    draws: 2,
    commands: 100,
    words: 50,
};

#[test]
fn a_taken_draw_is_drawn_from_the_check_s_lists_and_then_whole() {
    let device = software_gpu::device().unwrap();
    let [corners, drawn, counts] =
        [200, 3_200, 56].map(|bytes| com::create_card_buffer(device.as_ptr(), bytes).unwrap());
    let needs = Arc::new(Needs::new());
    let slot = slot(device.as_ptr(), ROOM, (&corners, &drawn, &counts), &needs).unwrap();
    let frame = &slot.frame;
    let own = D3d12IndexBufferView {
        at: com::gpu_address(corners.as_ptr()),
        bytes: 200,
        format: 57,
    };
    let game_s = D3d12IndexBufferView {
        at: 0x1000,
        bytes: 1_800,
        format: 57,
    };
    let (drawn, counts) = (drawn.as_ptr().addr(), counts.as_ptr().addr());
    let expected = |number: u64| {
        let count = 32 + number * 8;
        [
            Told::Indices(own),
            Told::Execute(SIGNATURE, 48, drawn, number * 48 * 32, counts, count),
            Told::Indices(game_s),
            Told::Execute(SIGNATURE, 1, COMMANDS, 640, counts, count + 4),
        ]
    };

    let list = List::new();
    assert!(frame.draw(&TREE, &call(&list, COMMANDS)));
    assert_eq!(told(), expected(0));

    // a draw the check does not take leaves the list and the room alone
    let two = Draw { most: 2, ..TREE };
    assert!(!frame.draw(&two, &call(&list, COMMANDS)));
    // and so does one whose commands lie in another buffer
    assert!(!frame.draw(&TREE, &call(&list, 0x900)));
    assert_eq!(told(), []);
    assert_eq!(frame.draws(), 1);

    assert!(frame.draw(&TREE, &call(&list, COMMANDS)));
    assert_eq!(told(), expected(1));
    // the third has no room
    assert!(!frame.draw(&TREE, &call(&list, COMMANDS)));
    assert_eq!(told(), []);
    assert_eq!(frame.draws(), 2);
}
