//! What a taken draw records into the game's list and into the check's own,
//! told by stand ins for both. The check itself runs in the tests of the
//! crate that has its shaders.

use std::cell::RefCell;

use acevo_sys::d3d12::{D3d12IndirectArgumentDesc, ID3d12GraphicsCommandListVtbl};

use super::*;
use crate::pass_draws::{Indices, Pass, Vertices};
use crate::software_gpu;
use crate::visible_triangles::needs::{FEWEST_GUESS, FEWEST_LOOK};

#[derive(Debug, PartialEq)]
enum Told {
    Indices(D3d12IndexBufferView),
    /// The signature, the most commands, their buffer and place, and the
    /// buffer and place of their number.
    Execute(usize, u32, usize, u64, usize, u64),
}

thread_local! {
    /// What was told, each with the list it was told to.
    static TOLD: RefCell<Vec<(usize, Told)>> = const { RefCell::new(Vec::new()) };
}

fn told() -> Vec<(usize, Told)> {
    TOLD.take()
}

fn tell(list: *mut c_void, one: Told) {
    TOLD.with_borrow_mut(|told| told.push((list.addr(), one)));
}

unsafe extern "system" fn set_indices(list: *mut c_void, view: *const D3d12IndexBufferView) {
    // SAFETY: the view outlives the call.
    tell(list, Told::Indices(unsafe { view.read() }));
}

unsafe extern "system" fn execute(
    list: *mut c_void,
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
    tell(list, one);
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
        each_eye: false,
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
    by_number: false,
    wind: None,
};

const ROOM: Room = Room {
    draws: 2,
    commands: 400,
    words: 50,
    masks: 8,
};

const GAME_S: D3d12IndexBufferView = D3d12IndexBufferView {
    at: 0x1000,
    bytes: 1_800,
    format: 57,
};

struct Bench {
    frame: Frame,
    needs: Arc<BothNeeds>,
    corners: D3d12IndexBufferView,
    /// The buffers of the commands and of the counts.
    drawn: usize,
    counts: usize,
}

impl Bench {
    fn new() -> Bench {
        let device = software_gpu::device().unwrap();
        let [corners, drawn, counts] = [200, 12_800, 128]
            .map(|bytes| com::create_card_buffer(device.as_ptr(), bytes).unwrap());
        let needs = Arc::new([FEWEST_GUESS, FEWEST_LOOK].map(Needs::new));
        let shared = Shared {
            corners: &corners,
            drawn: &drawn,
            counts: &counts,
        };
        Bench {
            frame: Frame::new(device.as_ptr(), ROOM, shared, &needs).unwrap(),
            needs,
            corners: D3d12IndexBufferView {
                at: com::gpu_address(corners.as_ptr()),
                bytes: 200,
                format: 57,
            },
            drawn: drawn.as_ptr().addr(),
            counts: counts.as_ptr().addr(),
        }
    }

    /// A draw of up to so many commands of the check's own from this one on,
    /// counted at this place.
    fn own(&self, list: &List, (most, first): (u32, u64), count: u64) -> [(usize, Told); 2] {
        let run = Told::Execute(SIGNATURE, most, self.drawn, first * 32, self.counts, count);
        [Told::Indices(self.corners), run].map(|told| (list.as_ptr().addr(), told))
    }

    /// The game's own corners again.
    fn game_s(list: &List) -> (usize, Told) {
        (list.as_ptr().addr(), Told::Indices(GAME_S))
    }

    /// The game's own command, where the count at this place says so.
    fn whole(&self, list: &List, count: u64) -> (usize, Told) {
        let run = Told::Execute(SIGNATURE, 1, COMMANDS, 640, self.counts, count);
        (list.as_ptr().addr(), run)
    }
}

#[test]
fn a_draw_of_a_depth_pass_goes_into_both_lists() {
    let bench = Bench::new();
    let (list, second) = (List::new(), List::new());
    let record = |draw: &Draw, commands| {
        let call = call(&list, commands);
        bench.frame.record_depth(draw, &call, second.as_ptr())
    };
    // the guess's part in the game's list, the rest and the whole model in the other
    let expected = |first: u64, counts: u64| {
        let mut told = Vec::from(bench.own(&list, (16, first), counts));
        told.push(Bench::game_s(&list));
        told.extend(bench.own(&second, (48, first + 16), counts + 8));
        told.push(Bench::game_s(&second));
        told.push(bench.whole(&second, counts + 12));
        told
    };
    assert!(record(&TREE, COMMANDS));
    assert_eq!(told(), expected(0, 64));

    // a draw the check does not take leaves the lists and the room alone
    let two = Draw { most: 2, ..TREE };
    assert!(!record(&two, COMMANDS));
    // and so does one whose commands or things lie in another buffer
    assert!(!record(&TREE, 0x900));
    let mut elsewhere = TREE;
    elsewhere.things.at = 0x3100;
    assert!(!record(&elsewhere, COMMANDS));
    assert_eq!(told(), []);
    assert_eq!(bench.frame.draws(), [1, 0]);

    assert!(record(&TREE, COMMANDS));
    assert_eq!(told(), expected(64, 80));
    // the third has no room
    assert!(!record(&TREE, COMMANDS));
    assert_eq!(told(), []);
    assert_eq!(bench.frame.draws(), [2, 0]);
    // three times 16 and 48, the refused one among them
    assert_eq!(bench.frame.commands(), 192);
}

#[test]
fn a_draw_of_the_main_pass_draws_what_both_looks_found_and_then_the_whole() {
    let bench = Bench::new();
    let list = List::new();
    // what the model needed lately in each look
    let [guess, look] = &*bench.needs;
    guess.learn(0x1000, 60);
    look.learn(0x1000, 40);
    // the counts of the main pass stand behind those of two draws of 16 bytes
    for (first, counts) in [(0, 96), (182, 104)] {
        assert!(bench.frame.draw_main(&TREE, &call(&list, COMMANDS)));
        // 60 and 40 with half as much again and 16 more
        let mut expected = Vec::from(bench.own(&list, (106 + 76, first), counts));
        expected.push(Bench::game_s(&list));
        expected.push(bench.whole(&list, counts + 4));
        assert_eq!(told(), expected);
    }
    assert_eq!(bench.frame.draws(), [0, 2]);
    assert!(!bench.frame.draw_main(&TREE, &call(&list, COMMANDS)));
    assert_eq!(told(), []);
}

#[test]
fn a_draw_that_counts_its_things_unlike_its_view_stays_the_game_s() {
    let mut bench = Bench::new();
    for both_eyes in [false, true] {
        bench.frame.view.both_eyes = both_eyes;
        for each_eye in [false, true] {
            let (list, second) = (List::new(), List::new());
            let call = Call {
                each_eye,
                ..call(&list, COMMANDS)
            };
            let own = each_eye == both_eyes;
            let drawn = bench.frame.record_depth(&TREE, &call, second.as_ptr());
            assert_eq!(drawn, own, "in the depth");
            assert_eq!(told().is_empty(), !own);
            assert_eq!(bench.frame.draw_main(&TREE, &call), own, "in the main pass");
            assert_eq!(told().is_empty(), !own);
        }
        bench.frame.shares = Shares::default();
    }
}

#[test]
fn a_model_s_need_is_learned_for_each_look_by_itself() {
    let bench = Bench::new();
    let list = List::new();
    let call = call(&list, COMMANDS);
    assert!(bench.frame.record_depth(&TREE, &call, list.as_ptr()));
    let mut other = TREE;
    other.indices.at = 0x5000;
    assert!(bench.frame.record_depth(&other, &call, list.as_ptr()));
    // what was asked for stands behind the totals and the counts of both passes
    let mut counted = vec![0; 32];
    counted[28..].copy_from_slice(&[100, 200, 300, 400]);
    bench.frame.learn(&counted);
    let shares = |model| {
        let both = bench.needs.each_ref();
        both.map(|needs| needs.share(model))
    };
    assert_eq!(shares(0x1000), [166, 316]);
    assert_eq!(shares(0x5000), [466, 616]);
}

#[test]
fn a_draw_goes_into_the_list_its_stretch_has() {
    let bench = Bench::new();
    let frame = &bench.frame;
    let device = software_gpu::device().unwrap();
    // a command of nothing but a draw needs no root signature
    let draws = [D3d12IndirectArgumentDesc {
        kind: 1,
        ..D3d12IndirectArgumentDesc::default()
    }];
    let signature = com::create_command_signature(device.as_ptr(), ptr::null_mut(), 32, &draws);
    let signature = signature.unwrap();
    let list = List::new();
    let call = Call {
        list: list.as_ptr(),
        signature: signature.as_ptr(),
        commands: frame.drawn.as_ptr(),
        each_eye: false,
    };
    let two = Draw { most: 2, ..TREE };
    let [none, one] = [(); 2].map(|()| frame.open_echo().unwrap());
    assert!(!frame.draw_depth(&two, &call, none));
    assert!(
        !frame.draw_depth(&TREE, &call, 16),
        "a list that is not there"
    );
    assert_eq!(told(), []);
    assert!(frame.draw_depth(&TREE, &call, one));
    // two corners and a command of its own, the rest went into the other list
    assert_eq!(told().len(), 3);
    assert_eq!(frame.buffers(), (frame.drawn.as_ptr(), 0x3000));
    frame.close_echo(none);
    frame.close_echo(one);
    let own = frame.echoes[one].list.as_ptr();
    assert_eq!(frame.second_lists().unwrap(), [own]);
}

#[test]
fn a_table_takes_its_entries_and_nothing_past_them() {
    let device = software_gpu::device().unwrap();
    let table = Table::<u32>::new(device.as_ptr(), 3).unwrap();
    for number in 0..4 {
        table.write(number, 70 + number);
    }
    // the memory of a buffer goes on for 64 KB, whatever was asked for
    // SAFETY: the mapping holds more than four words, and nobody writes them now.
    let words = unsafe { table.entries.cast::<[u32; 4]>().read() };
    assert_eq!(words, [70, 71, 72, 0]);
    assert_eq!(table.address(), com::gpu_address(table.object.as_ptr()));
}

#[test]
fn only_lists_that_draw_something_go_and_only_whole_ones() {
    let mut bench = Bench::new();
    let picture = |bench: &Bench| Picture {
        size: [16, 16],
        levels: Levels::of([16, 16]).unwrap(),
        levels_buffer: bench.frame.drawn.clone(),
        rows: bench.frame.drawn.clone(),
    };
    for _ in 0..2 {
        let frame = &bench.frame;
        assert_eq!([(); 3].map(|()| frame.open_echo()), [0, 1, 2].map(Some));
        let holders = [0, 1, 2].map(|number| frame.echo_holder(number).unwrap());
        assert!(holders[0] != holders[1] && holders[1] != holders[2]);
        // the first draws nothing
        for number in [1, 2] {
            frame.echoes[number].draws.store(true, Ordering::Relaxed);
        }
        frame.close_echo(0);
        frame.close_echo(1);
        assert_eq!(frame.second_lists(), None, "one is still open");
        frame.close_echo(2);
        let own = [1, 2].map(|number: usize| frame.echoes[number].list.as_ptr());
        assert_eq!(frame.second_lists().unwrap(), own);
        // the next frame starts with none
        let texture = ptr::without_provenance_mut(0x900);
        let next = picture(&bench);
        let view = View {
            samples: 4,
            ..View::default()
        };
        let tables = Tables {
            start: 0x10_0000,
            step: 32,
        };
        bench.frame.start(next, view, (texture, tables));
        assert_eq!(bench.frame.second_lists().unwrap(), []);
        assert_eq!((bench.frame.depth, bench.frame.view), (texture, view));
        assert_eq!(bench.frame.tables, tables);
    }
    let opened = (0..20).filter_map(|_| bench.frame.open_echo()).count();
    assert_eq!(opened, 16);
    assert_eq!(bench.frame.echo_holder(16), None);
}
