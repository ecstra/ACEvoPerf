//! What a taken draw records into the game's list and into the check's own,
//! told by stand ins for both. The check itself runs in the tests of the
//! crate that has its shaders.

use std::cell::RefCell;

use acevo_sys::d3d12::{D3d12IndirectArgumentDesc, ID3d12GraphicsCommandListVtbl};

use super::*;
use crate::model_lists::{Behind, Boxes};
use crate::pass_draws::{Asked, Indices, Pass, Vertices};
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

/// A command of nothing but a draw, which needs no root signature.
fn plain_signature(device: &Owned) -> Owned {
    let draw = D3d12IndirectArgumentDesc {
        kind: 1,
        ..D3d12IndirectArgumentDesc::default()
    };
    com::create_command_signature(device.as_ptr(), ptr::null_mut(), 32, &[draw]).unwrap()
}

fn one_call(list: &List) -> OneCall {
    OneCall {
        list: list.as_ptr(),
        each_eye: false,
    }
}

/// A house of 600 triangles, which are three pieces.
const HOUSE: One = One {
    pass: TREE.pass,
    indices: Indices {
        at: 0x5000,
        bytes: 90_000,
        format: 42,
    },
    model: Vertices {
        at: 0x6000,
        bytes: 8_800,
        stride: 44,
    },
    asked: Asked {
        corners: 1_800,
        times: 1,
        first: 600,
        base: 7,
        first_time: 0,
    },
    values: 0x9100,
    by_number: false,
};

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
    // the notes of seven pieces
    masks: 56,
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
    /// The buffers of the commands and of the counts, and the signature of a
    /// plain draw.
    drawn: usize,
    counts: usize,
    plain: usize,
}

impl Bench {
    fn new() -> Bench {
        let device = software_gpu::device().unwrap();
        let [corners, drawn, counts] = [200, 12_800, 128]
            .map(|bytes| com::create_card_buffer(device.as_ptr(), bytes).unwrap());
        let needs = Arc::new([FEWEST_GUESS, FEWEST_LOOK].map(Needs::new));
        let plain = plain_signature(&device);
        let shared = Shared {
            corners: &corners,
            drawn: &drawn,
            counts: &counts,
            plain: &plain,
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
            plain: plain.as_ptr().addr(),
        }
    }

    /// The same as `own` and `whole` for a house, whose commands hold nothing
    /// but a draw, eight bytes in, and whose numbers for the whole of it stand
    /// in a table of the mod's.
    fn own_plain(&self, list: &List, (most, first): (u32, u64), count: u64) -> [(usize, Told); 2] {
        let own = first * 32 + 8;
        let run = Told::Execute(self.plain, most, self.drawn, own, self.counts, count);
        [Told::Indices(self.corners), run].map(|told| (list.as_ptr().addr(), told))
    }

    fn whole_plain(&self, list: &List, (table, at): (usize, u64), count: u64) -> (usize, Told) {
        let run = Told::Execute(self.plain, 1, table, at, self.counts, count);
        (list.as_ptr().addr(), run)
    }

    fn house_s(list: &List) -> (usize, Told) {
        let own = D3d12IndexBufferView {
            at: 0x5000,
            bytes: 90_000,
            format: 42,
        };
        (list.as_ptr().addr(), Told::Indices(own))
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
fn a_house_goes_into_both_lists_of_a_depth_pass() {
    let bench = Bench::new();
    let (list, second) = (List::new(), List::new());
    let frame = &bench.frame;
    let record = |one: &One| frame.record_depth_alone(one, &one_call(&list), second.as_ptr());
    let table = frame.depth_table.object.as_ptr().addr();
    // three commands for each look, and an entry of 80 bytes with the numbers 52 in
    let expected = |number: u64, first: u64, counts: u64| {
        let mut told = Vec::from(bench.own_plain(&list, (3, first), counts));
        told.push(Bench::house_s(&list));
        told.extend(bench.own_plain(&second, (3, first + 3), counts + 8));
        told.push(Bench::house_s(&second));
        let asked = (table, number * 80 + 52);
        told.push(bench.whole_plain(&second, asked, counts + 12));
        told
    };
    assert_eq!(frame.alone(), (None, [0, 0]));
    assert!(record(&HOUSE));
    assert_eq!(told(), expected(0, 0, 64));
    let work = |number| AloneWork {
        number,
        vertices: 0x6000,
        indices: 0x5000,
        pieces: 3,
    };
    assert_eq!(frame.alone_work().collect::<Vec<_>>(), [work(0)]);

    // one the check does not look at leaves the lists and the room alone
    let mut small = HOUSE;
    small.asked.corners = 1_533;
    assert!(!record(&small));
    // and so does one whose values lie out of a shader's reach
    let far = |values| One { values, ..HOUSE };
    assert!(!record(&far(0x9100 + (1 << 31))));
    assert_eq!(told(), []);
    assert_eq!((frame.draws(), frame.commands()), ([1, 0], 6));

    assert!(record(&far(0x9000)));
    assert_eq!(told(), expected(1, 6, 80));
    assert_eq!(frame.alone(), (Some(0x9000), [6, 6]));
    assert_eq!(frame.alone_work().collect::<Vec<_>>(), [work(0), work(1)]);
    // there are notes for seven pieces, and this one wants the seventh and two more
    assert!(!record(&HOUSE));
    assert_eq!(told(), []);
    assert_eq!(frame.draws(), [2, 0]);
}

#[test]
fn a_house_goes_into_the_list_its_stretch_has() {
    let bench = Bench::new();
    let frame = &bench.frame;
    let list = List::new();
    let mut small = HOUSE;
    small.asked.corners = 3;
    let [none, one] = [(); 2].map(|()| frame.open_echo().unwrap());
    assert!(!frame.draw_depth_alone(&small, &one_call(&list), none));
    assert!(!frame.draw_depth_alone(&HOUSE, &one_call(&list), 16));
    assert_eq!(told(), []);
    assert!(frame.draw_depth_alone(&HOUSE, &one_call(&list), one));
    // the guess's part alone, the rest went into the other list
    assert_eq!(told().len(), 3);
    frame.close_echo(none);
    frame.close_echo(one);
    let own = frame.echoes[one].list.as_ptr();
    assert_eq!(frame.second_lists().unwrap(), [own]);
}

#[test]
fn a_house_in_the_main_pass_draws_what_both_looks_found_and_then_the_whole() {
    let bench = Bench::new();
    let list = List::new();
    let table = bench.frame.main_table.object.as_ptr().addr();
    // an entry of 48 bytes has the numbers 28 in
    for (number, first, counts) in [(0, 0, 96), (1, 6, 104)] {
        assert!(bench.frame.draw_main_alone(&HOUSE, &one_call(&list)));
        let mut expected = Vec::from(bench.own_plain(&list, (6, first), counts));
        expected.push(Bench::house_s(&list));
        let asked = (table, number * 48 + 28);
        expected.push(bench.whole_plain(&list, asked, counts + 4));
        assert_eq!(told(), expected);
    }
    // it asks for no notes, and nothing is handed out for it
    assert_eq!(bench.frame.alone(), (Some(0x9100), [0, 0]));
    assert!(!bench.frame.draw_main_alone(&HOUSE, &one_call(&list)));
    assert_eq!(told(), []);
}

#[test]
fn the_entry_of_a_draw_says_where_the_boxes_of_its_triangles_start() {
    let list = List::new();
    // no other test has lists here
    let (mut tree, mut house) = (TREE, HOUSE);
    (tree.indices.at, house.indices.at) = (0x77_0000, 0x78_0000);
    for (own, at, corners) in [
        (tree.indices, 1_800, tree.model.at),
        (house.indices, 90_004, house.model.at),
    ] {
        let boxes = Boxes {
            at,
            bytes: 240,
            corners,
        };
        let behind = Behind {
            own: own.bytes,
            second: false,
            boxes: Some(boxes),
        };
        model_lists::remember(own.at, behind);
    }
    let entries = |tree: &Draw, house: &One| {
        let frame = Bench::new().frame;
        assert_eq!(frame.boxed(), 0);
        assert!(frame.record_depth(tree, &call(&list, COMMANDS), list.as_ptr()));
        assert!(frame.record_depth_alone(house, &one_call(&list), list.as_ptr()));
        told();
        // SAFETY: the table has room for two entries in a row, and both were just written.
        let own = unsafe { frame.depth_table.entries.cast::<[DepthEntry; 2]>().read() };
        let written = own.map(|entry| (entry.indices, entry.boxes));
        (written, frame.boxed())
    };
    let [first, second] = [tree.indices.at, house.indices.at];
    assert_eq!(
        entries(&tree, &house),
        ([(first, 1_800), (second, 90_004)], 2)
    );
    // drawn with other corners than the boxes are of
    house.model.at += 0x100;
    assert_eq!(entries(&tree, &house), ([(first, 1_800), (second, 0)], 1));
    // and a model that has none
    assert_eq!(
        entries(&TREE, &house),
        ([(TREE.indices.at, 0), (second, 0)], 0)
    );
}

#[test]
fn a_house_and_a_tree_share_the_room_and_keep_apart() {
    let mut bench = Bench::new();
    let list = List::new();
    let frame = &bench.frame;
    assert!(frame.record_depth_alone(&HOUSE, &one_call(&list), list.as_ptr()));
    assert!(frame.record_depth(&TREE, &call(&list, COMMANDS), list.as_ptr()));
    let own = |work: AloneWork| (work.number, work.pieces);
    assert_eq!(frame.alone_work().map(own).collect::<Vec<_>>(), [(0, 3)]);
    // only the tree's need is learned, a house has all it can ask for
    let mut counted = vec![0; 32];
    counted[28..].copy_from_slice(&[100, 200, 30, 40]);
    frame.learn(&counted);
    let shares = |model| bench.needs.each_ref().map(|needs| needs.share(model));
    assert_eq!(shares(0x1000), [61, 76]);
    for other in [0, 0x5000] {
        assert_eq!(shares(other), [FEWEST_GUESS, FEWEST_LOOK]);
    }

    // in the next frame the first draw is a tree, and nothing of the house is left
    let picture = Picture {
        size: [16, 16],
        levels: Levels::of([16, 16]).unwrap(),
        levels_buffer: bench.frame.drawn.clone(),
        rows: bench.frame.drawn.clone(),
    };
    let texture = ptr::without_provenance_mut(0x900);
    let tables = Tables::default();
    bench
        .frame
        .start(picture, View::default(), (texture, tables));
    let frame = &bench.frame;
    assert_eq!(frame.alone(), (None, [0, 0]));
    assert!(frame.record_depth(&TREE, &call(&list, COMMANDS), list.as_ptr()));
    assert_eq!(frame.alone_work().count(), 0);
    told();
}

#[test]
fn a_house_drawn_for_another_number_of_eyes_than_its_view_has_stays_the_game_s() {
    let mut bench = Bench::new();
    for both_eyes in [false, true] {
        bench.frame.view.both_eyes = both_eyes;
        for each_eye in [false, true] {
            for times in [1, 2] {
                bench.frame.shares = Shares::default();
                let list = List::new();
                let call = OneCall {
                    each_eye,
                    ..one_call(&list)
                };
                let mut house = HOUSE;
                house.asked.times = times;
                let own = each_eye == both_eyes && (times == 2) == both_eyes;
                let drawn = bench.frame.draw_main_alone(&house, &call);
                assert_eq!(drawn, own, "{both_eyes}, {each_eye}, {times}");
                let drawn = bench.frame.record_depth_alone(&house, &call, list.as_ptr());
                assert_eq!(drawn, own, "{both_eyes}, {each_eye}, {times}");
                assert_eq!(told().is_empty(), !own);
            }
        }
    }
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
    let signature = plain_signature(&device);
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
