use std::arch::asm;
use std::sync::Mutex;
use std::sync::atomic::AtomicU64;

use super::*;

/// What the stand ins for the game's functions and the feature saw.
static DONE: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Where the made up card has the next list.
static ADDRESS: AtomicU64 = AtomicU64::new(0);

fn done(what: String) {
    DONE.lock().unwrap().push(what);
}

fn taken() -> Vec<String> {
    std::mem::take(&mut *DONE.lock().unwrap())
}

const MEMORY: *const c_void = ptr::without_provenance(0x5000);
const LOADS: *const c_void = ptr::without_provenance(0x6000);
const NAME: *const c_void = ptr::without_provenance(0x7000);

/// Fills the holder as the game does, from the bytes it is told.
unsafe extern "system-unwind" fn make(
    holder: *mut Holder,
    memory: *const c_void,
    loads: *const c_void,
    numbers: *const c_void,
    bytes: u64,
    wide: u32,
    name: *const c_void,
) -> *mut Holder {
    assert_eq!((memory, loads, name), (MEMORY, LOADS, NAME));
    let count = usize::try_from(bytes).unwrap() / 2;
    // SAFETY: the tests hand over as many numbers as they say.
    let numbers = unsafe { std::slice::from_raw_parts(numbers.cast::<u16>(), count) };
    let kind = if wide == 0 { "" } else { "wide " };
    done(format!("made {kind}{numbers:?}"));
    let made = Holder {
        bytes,
        format: wide,
        memory,
        buffer: ptr::without_provenance_mut(0x8000),
        view: Indices {
            at: ADDRESS.load(Ordering::Relaxed),
            bytes: u32::try_from(bytes).unwrap(),
            format: 57,
        },
    };
    // SAFETY: the tests hand over room for one.
    unsafe { holder.write(made) };
    holder
}

unsafe extern "system-unwind" fn gone(holder: *mut Holder) {
    // SAFETY: the tests hand over live holders alone.
    let at = unsafe { (*holder).view.at };
    done(format!("let go of {at:#X}"));
}

/// Shares by what the first corner starts with, so each case asks for its own.
fn share(model: &Model) -> Option<Vec<u16>> {
    let first = model.corners.first().copied();
    done(format!(
        "asked for {:?} of {} corners of {} with {} of outline, {first:?}",
        model.list,
        model.corners.len() / model.corner_bytes,
        model.corner_bytes,
        model.outline.len(),
    ));
    match first? {
        1 => Some(model.list.iter().map(|corner| corner % 2).collect()),
        2 => Some(vec![0]),
        3 => panic!("a feature that fails"),
        _ => None,
    }
}

/// The box of every block, whose numbers the card would have in these four
/// halves of words.
const ONE_BOX: Around = [[1.0; 3], [2.0; 3]];
const ONE: [u16; 2] = [0, 0x3F80];
const TWO: [u16; 2] = [0, 0x4000];

/// Puts boxes around by the second byte of the first corner, right ones, one
/// too many, none in a row, or none for a feature that fails.
fn around<Number>(model: &Model<Number>) -> Option<Vec<Around>> {
    let blocks = (model.list.len() / 3).div_ceil(32);
    match *model.corners.get(1)? {
        50 => Some(vec![ONE_BOX; blocks]),
        51 => Some(vec![ONE_BOX; blocks + 1]),
        52 => Some(Vec::new()),
        53 => panic!("a feature that fails"),
        _ => None,
    }
}

/// A level of a model, as much of it as the mod reads.
struct MadeUp([*const u8; layout::LEVEL_SOURCE / 8 + 1]);

impl MadeUp {
    fn new() -> MadeUp {
        MadeUp([ptr::null(); layout::LEVEL_SOURCE / 8 + 1])
    }

    fn points(mut self, at: usize, to: *const u8) -> MadeUp {
        self.0[at / 8] = to;
        self
    }

    fn with(self, at: usize, bytes: &[u8]) -> MadeUp {
        let range = bytes.as_ptr_range();
        self.points(at, range.start).points(at + 8, range.end)
    }

    /// The byte that says so is the lowest of a pointer's place.
    fn with_bones(self) -> MadeUp {
        self.points(layout::LEVEL_HAS_BONES, ptr::without_provenance(1))
    }

    /// With this holder of its corners on the card.
    fn on_card(self, holder: &[u64; 7]) -> MadeUp {
        self.points(layout::LEVEL_ON_CARD, holder.as_ptr().cast())
    }
}

/// The holder of corners that lie at this address of the card.
fn corners_at(address: u64) -> [u64; 7] {
    let mut holder = [0xDEAD; 7];
    holder[layout::CORNERS_VIEW / 8] = address;
    holder
}

/// Has the game make a list at this address of the card.
fn made(at: u64, list: &[u16], level: Level) -> Holder {
    made_with(at, (list, 0), level)
}

/// The same with numbers of this kind.
fn made_with<Number>(at: u64, (list, wide): (&[Number], u32), level: Level) -> Holder {
    ADDRESS.store(at, Ordering::Relaxed);
    let mut holder = std::mem::MaybeUninit::uninit();
    let bytes = u64::try_from(size_of_val(list)).unwrap();
    // SAFETY: the holder has room, and the numbers and the level live for the call.
    let answer = unsafe {
        on_make(
            holder.as_mut_ptr(),
            MEMORY,
            LOADS,
            list.as_ptr().cast(),
            bytes,
            wide,
            NAME,
            level,
        )
    };
    assert_eq!(answer, holder.as_mut_ptr());
    // SAFETY: the stand in filled it.
    unsafe { holder.assume_init() }
}

fn let_go(holder: &mut Holder) {
    // SAFETY: a live holder of the test's own.
    unsafe { on_gone(holder) };
}

const LIST: [u16; 3] = [4, 5, 7];

#[test]
fn a_model_s_second_list_lies_behind_its_own_until_the_game_lets_go() {
    let sharing = Sharing {
        share,
        gone: |bytes| done(format!("gone {bytes}")),
    };
    let boxing = Boxing {
        short: around,
        long: around,
        gone: |bytes| done(format!("{bytes} bytes of boxes gone")),
    };
    assert!(INSTALLED.set(Installed { make, gone }).is_ok());
    assert!(SHARING.set(sharing).is_ok());
    assert!(BOXING.set(boxing).is_ok());

    let corners = [1_u8; 2 * 44];
    let level = MadeUp::new().with(layout::LEVEL_CORNERS, &corners);
    let mut first = made(0x10_0000, &LIST, level.0.as_ptr());
    assert_eq!(
        taken(),
        [
            "asked for [4, 5, 7] of 2 corners of 44 with 0 of outline, Some(1)",
            "made [4, 5, 7, 0, 1, 1]"
        ]
    );
    // the game reads back what it asked for
    let own = Indices {
        at: 0x10_0000,
        bytes: 6,
        format: 57,
    };
    assert_eq!((first.bytes, first.view), (6, own));
    let behind = Indices {
        at: 0x10_0006,
        ..own
    };
    assert_eq!(second(own), Some(behind));
    // neither one at another place nor one of another length is that list
    assert_eq!(second(behind), None);
    assert_eq!(second(Indices { bytes: 12, ..own }), None);

    let_go(&mut first);
    assert_eq!(taken(), ["gone 6", "let go of 0x100000"]);
    assert_eq!(second(own), None);

    a_list_at_an_address_used_again_has_only_what_it_was_made_with(own);
    the_corners_are_found_where_the_game_has_them();
    a_model_without_a_second_list_is_made_as_the_game_has_it();
    a_model_s_boxes_lie_behind_all_of_its_numbers();
    a_long_list_has_boxes_and_no_second_one();
    boxes_that_may_not_fit_are_left_out();
}

/// The corners of a model the first two bytes ask for this of.
fn asking(second: u8, boxes: u8) -> [u8; 44] {
    let mut corners = [0; 44];
    corners[..2].copy_from_slice(&[second, boxes]);
    corners
}

fn a_model_s_boxes_lie_behind_all_of_its_numbers() {
    let (address, card) = (0x40_0000, corners_at(0x99_0000));
    // alone, and behind a second list
    for (first, numbers) in [(0, &[4, 5, 7, 0][..]), (1, &[4, 5, 7, 0, 1, 1])] {
        let corners = asking(first, 50);
        let level = MadeUp::new()
            .with(layout::LEVEL_CORNERS, &corners)
            .on_card(&card);
        let mut holder = made(address, &LIST, level.0.as_ptr());
        let with_boxes = [numbers, &[ONE; 3].concat(), &[TWO; 3].concat()].concat();
        assert_eq!(taken()[1..], [format!("made {with_boxes:?}")]);
        // the game reads back what it asked for
        assert_eq!((holder.bytes, holder.view.bytes), (6, 6));
        let own = holder.view;
        let behind = u32::try_from(numbers.len() * 2).unwrap();
        assert_eq!(boxes(own, 0x99_0000), Some(behind));
        assert_eq!(second(own).is_some(), first == 1);
        rest_boxes(true);
        assert_eq!(boxes(own, 0x99_0000), None);
        rest_boxes(false);
        // the same list with other corners, and other lists
        assert_eq!(boxes(own, 0x99_0100), None);
        let [elsewhere, longer] = [(address + 6, 6), (address, 12)];
        for (at, bytes) in [elsewhere, longer] {
            assert_eq!(boxes(Indices { at, bytes, ..own }, 0x99_0000), None);
        }

        let_go(&mut holder);
        let mut told = vec!["24 bytes of boxes gone", "let go of 0x400000"];
        if first == 1 {
            told.insert(0, "gone 6");
        }
        assert_eq!(taken(), told);
        assert_eq!(boxes(own, 0x99_0000), None);
    }
}

fn a_long_list_has_boxes_and_no_second_one() {
    let (corners, card) = (asking(1, 50), corners_at(0x99_0000));
    let level = MadeUp::new()
        .with(layout::LEVEL_CORNERS, &corners)
        .on_card(&card);
    // 33 triangles are two blocks
    let list = [70_000_u32; 99];
    let mut holder = made_with(0x50_0000, (&list, 1), level.0.as_ptr());
    let own = [0x1170_u16, 1].repeat(99);
    let one_box = [[ONE; 3].concat(), [TWO; 3].concat()].concat();
    let all = [own, one_box.repeat(2)].concat();
    assert_eq!(taken(), [format!("made wide {all:?}")]);
    assert_eq!((holder.bytes, holder.view.bytes), (396, 396));
    assert_eq!(boxes(holder.view, 0x99_0000), Some(396));
    assert_eq!(second(holder.view), None);
    let_go(&mut holder);
    assert_eq!(taken(), ["48 bytes of boxes gone", "let go of 0x500000"]);
    // a kind of numbers the mod does not know
    made_with(0x50_0000, (&LIST, 2), level.0.as_ptr());
    assert_eq!(taken(), ["made wide [4, 5, 7]"]);
}

fn boxes_that_may_not_fit_are_left_out() {
    let (somewhere, nowhere) = (corners_at(0x99_0000), corners_at(0));
    // too many, none in a row, a feature that fails, and none at all
    for asks in [51, 52, 53, 54] {
        let corners = asking(0, asks);
        let level = MadeUp::new()
            .with(layout::LEVEL_CORNERS, &corners)
            .on_card(&somewhere);
        let holder = made(0x60_0000, &LIST, level.0.as_ptr());
        assert_eq!(taken()[1..], ["made [4, 5, 7]"], "{asks}");
        assert_eq!(boxes(holder.view, 0x99_0000), None);
    }
    // corners the card does not have
    let corners = asking(0, 50);
    let level = || MadeUp::new().with(layout::LEVEL_CORNERS, &corners);
    for level in [level(), level().on_card(&nowhere)] {
        let holder = made(0x60_0000, &LIST, level.0.as_ptr());
        assert_eq!(taken()[1..], ["made [4, 5, 7]"]);
        assert_eq!(boxes(holder.view, 0), None);
    }
    // one feature's fault takes nothing from the other
    for (first, asks) in [(1, 53), (3, 50)] {
        let corners = asking(first, asks);
        let level = MadeUp::new()
            .with(layout::LEVEL_CORNERS, &corners)
            .on_card(&somewhere);
        let holder = made(0x60_0000, &LIST, level.0.as_ptr());
        taken();
        assert_eq!(second(holder.view).is_some(), first == 1);
        assert_eq!(boxes(holder.view, 0x99_0000).is_some(), asks == 50);
    }
}

fn a_list_at_an_address_used_again_has_only_what_it_was_made_with(own: Indices) {
    let [shares, does_not] = [[1_u8; 44], [0; 44]];
    let shares = MadeUp::new().with(layout::LEVEL_CORNERS, &shares);
    let does_not = MadeUp::new().with(layout::LEVEL_CORNERS, &does_not);
    let mut first = made(own.at, &LIST, shares.0.as_ptr());
    let_go(&mut first);
    let mut other = made(own.at, &LIST, does_not.0.as_ptr());
    assert_eq!(second(own), None);
    taken();
    // and letting go of it tells nobody
    let_go(&mut other);
    assert_eq!(taken(), ["let go of 0x100000"]);
}

fn the_corners_are_found_where_the_game_has_them() {
    let (plain, bones, outline) = ([0_u8; 44], [9_u8; 3 * 60], [7_u8; 32]);
    let holds = MadeUp::new()
        .with(layout::LEVEL_CORNERS, &plain)
        .with(layout::LEVEL_CORNERS_WITH_BONES, &bones)
        .with(layout::LEVEL_OUTLINES, &outline);
    let holds = holds.0.as_ptr().cast::<u8>();
    let asked = |level: &MadeUp| {
        made(0x20_0000, &LIST, level.0.as_ptr());
        taken().swap_remove(0)
    };
    // a level may have its corners in another one, the kind of them is its own
    let elsewhere = |level: MadeUp| level.points(layout::LEVEL_SOURCE, holds);
    assert_eq!(
        asked(&elsewhere(MadeUp::new())),
        "asked for [4, 5, 7] of 1 corners of 44 with 32 of outline, Some(0)"
    );
    assert_eq!(
        asked(&elsewhere(MadeUp::new().with_bones())),
        "asked for [4, 5, 7] of 3 corners of 60 with 32 of outline, Some(9)"
    );
    // one with none in memory
    assert_eq!(
        asked(&MadeUp::new()),
        "asked for [4, 5, 7] of 0 corners of 44 with 0 of outline, None"
    );
}

fn a_model_without_a_second_list_is_made_as_the_game_has_it() {
    // none given, one of another length, a feature that fails
    for first in [0_u8, 2, 3] {
        let corners = [first; 44];
        let level = MadeUp::new().with(layout::LEVEL_CORNERS, &corners);
        let holder = made(0x30_0000, &LIST, level.0.as_ptr());
        assert_eq!(taken()[1..], ["made [4, 5, 7]"], "{first}");
        assert_eq!((holder.bytes, holder.view.bytes), (6, 6));
        assert_eq!(second(holder.view), None);
    }
    // without a level nothing is asked
    let holder = made(0x30_0000, &LIST, ptr::null());
    assert_eq!(taken(), ["made [4, 5, 7]"]);
    assert_eq!(second(holder.view), None);
}

#[test]
fn the_level_reaches_the_mod_behind_the_game_s_seven_arguments() {
    extern "system" fn made(
        first: usize,
        second: usize,
        third: usize,
        fourth: usize,
        fifth: usize,
        sixth: u32,
        seventh: usize,
        level: usize,
    ) -> usize {
        assert_eq!([first, second, third, fourth], [11, 12, 13, 14]);
        assert_eq!((fifth, sixth, seventh, level), (15, 16, 17, 18));
        99
    }
    let made =
        made as extern "system" fn(usize, usize, usize, usize, usize, u32, usize, usize) -> usize;
    let code = with_level(made as usize);
    // wrong code is not run, since Windows shows a crash of it on the screen
    assert_eq!(code[..5], [0x48, 0x89, 0x74, 0x24, 0x40]);
    assert_eq!(code[5..], code::jump(made as usize));
    let cave = Cave::reserve(Image::main().unwrap(), code.len()).unwrap();
    cave.fill(&code).unwrap();
    let answered: usize;
    // SAFETY: the stub jumps to a function of the ABI's own, with the stack on a 16 byte boundary, the shadow space and all four stack arguments in their places.
    unsafe {
        asm!(
            "mov r12, rsp",
            "and rsp, -16",
            "sub rsp, 0x40",
            "mov qword ptr [rsp+0x20], 15",
            "mov qword ptr [rsp+0x28], 16",
            "mov qword ptr [rsp+0x30], 17",
            "mov qword ptr [rsp+0x38], 0",
            "call {code}",
            "mov rsp, r12",
            code = in(reg) cave.address(),
            in("rcx") 11_usize,
            in("rdx") 12_usize,
            in("r8") 13_usize,
            in("r9") 14_usize,
            in("rsi") 18_usize,
            out("r12") _,
            lateout("rax") answered,
            clobber_abi("system"),
        );
    }
    assert_eq!(answered, 99);
}
