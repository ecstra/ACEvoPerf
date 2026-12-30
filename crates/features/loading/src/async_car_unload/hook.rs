//! How the game takes a car out that goes, at each known build's own spots.
//! Here a feature gets the two parts of it that are nothing but memory, to
//! give them back where they do not hold a frame up. Its sets of materials go
//! over the next frames, and the row of all cars is closed by its last one
//! alone, where the game copied each car behind the gap.

#![expect(
    unsafe_code,
    reason = "the hooks this fix has in the game, and the memory of the game it gives back"
)]

pub mod sets;

use std::ptr;
use std::sync::OnceLock;

use engine::guard::guard;
use engine::patch::{Cave, PatchError, call_instead, overwrite, redirect_call};
use game::{Unknown, running};

use super::places::{BLOCK_LEN, HEAD_LAST, Places};

/// The game's letting go of a row of shared pointers.
type LetGo = unsafe extern "system-unwind" fn(row: *mut [usize; 3]);

/// The game's giving back of memory.
type Free = unsafe extern "system-unwind" fn(memory: usize, len: usize);

/// What stands where the game let go of a row, and where it gave back a chain.
type OnRow = unsafe extern "system-unwind" fn(row: *mut [usize; 3]);
type OnChain = unsafe extern "system-unwind" fn(head: usize);

/// The game's own functions, which work on any thread.
#[derive(Clone, Copy, Debug)]
struct Own {
    let_go: LetGo,
    free: Free,
}

/// A part of a car that nothing in the game knows any more. It is given back
/// as it is dropped, on whichever thread that is.
#[derive(Debug)]
pub struct Part {
    own: Own,
    what: What,
}

#[derive(Debug)]
enum What {
    /// The row of its animations, its start, its end and the end of its
    /// memory. Each is a shared pointer, whose count goes down in one step,
    /// and an animation is made of nothing but memory.
    Animations([usize; 3]),
    /// The head of a chain of blocks of a material.
    Chain(usize),
}

impl Drop for Part {
    fn drop(&mut self) {
        match &mut self.what {
            // SAFETY: the game's own function with a row the game handed over, once, and this value is the only one that has it.
            What::Animations(row) => unsafe { (self.own.let_go)(row) },
            // SAFETY: the game handed the chain over, once, and this value is the only one that has it.
            What::Chain(head) => unsafe { give_back(self.own.free, *head) },
        }
    }
}

/// Gives back each block of a chain and then its head, as the game does.
///
/// # Safety
/// `head` is that of a chain of the game's that nobody else has, and `free`
/// its giving back of memory.
unsafe fn give_back(free: Free, head: usize) {
    // SAFETY: the caller vouches for the head, which has the last block there, itself where there is none.
    let last = unsafe { word(head.wrapping_add(HEAD_LAST)).read() };
    // SAFETY: as above, and each block starts with the next one.
    unsafe { word(last).write(0) };
    // SAFETY: as above, for the head.
    let mut next = unsafe { word(head).read() };
    while next != 0 {
        let block = next;
        // SAFETY: as above, for the block.
        next = unsafe { word(block).read() };
        // SAFETY: the game gives back each block this way, and nobody has it any more.
        unsafe { free(block, BLOCK_LEN) };
    }
    // SAFETY: as above, for the head.
    unsafe { free(head, BLOCK_LEN) };
}

/// The eight bytes at `address`.
fn word(address: usize) -> *mut usize {
    ptr::with_exposed_provenance_mut(address)
}

/// Takes a part on the game's thread and answers at once. One that is dropped
/// there is given back there, as the game did it.
pub type Take = fn(Part);

/// Set before any call reaches the mod.
static HANDED: OnceLock<(Own, Take)> = OnceLock::new();

/// Why a car goes as it always did.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know how {0} removes a car")]
    NotOnThisBuild(&'static str),
    #[error("the cars that go are already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and every byte, then hands `take` the parts of each car
/// that goes.
pub fn install(take: Take) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if HANDED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let (image, version) = running()?;
    let car = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&car.runs())?;
    let own = Own {
        // SAFETY: the checked function takes the row in rcx and answers nothing.
        let_go: unsafe { std::mem::transmute::<usize, LetGo>(image.at(car.row)?) },
        // SAFETY: the checked calls of it pass the memory in rcx and its length in edx, and read no answer.
        free: unsafe { std::mem::transmute::<usize, Free>(image.at(car.free)?) },
    };
    let (row, chain): (OnRow, OnChain) = (on_row, on_chain);
    let row = Cave::to(image, row as usize)?;
    let chain = Cave::to(image, chain as usize)?;
    let out_of_reach = PatchError::OutOfReach;
    let call = car.animations.checked_add(car.call_at);
    let head = car.chain.checked_add(car.chain_at);
    let next_car = car.gap.run.checked_add(car.gap.at);
    let (Some(call), Some(head), Some(next_car), Some(next_car_bytes)) =
        (call, head, next_car, car.gap.own())
    else {
        return Err(out_of_reach.into());
    };
    let gives_way = car.chain_bytes.get(car.chain_at..).ok_or(out_of_reach)?;
    if HANDED.set((own, take)).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    redirect_call(image, call, car.row_way, row.address())?;
    call_instead(image, head, gives_way, chain.address())?;
    if !sets::install(image, car)? {
        return Err(InstallError::AlreadyInstalled);
    }
    overwrite(image, next_car, next_car_bytes, &car.last_fills_gap)?;
    Ok(())
}

/// The game lets go of a car's animations.
unsafe extern "system-unwind" fn on_row(row: *mut [usize; 3]) {
    // SAFETY: the game's row, which nobody else has any more. It is left empty, as the game's own function leaves it.
    let row = unsafe { row.replace([0; 3]) };
    if row != [0; 3] {
        hand_over(What::Animations(row));
    }
}

/// The game gives back a chain of blocks of a material.
unsafe extern "system-unwind" fn on_chain(head: usize) {
    hand_over(What::Chain(head));
}

fn hand_over(what: What) {
    let Some(&(own, take)) = HANDED.get() else {
        return;
    };
    let part = Part { own, what };
    // a failure in there drops the part, which gives it back here
    guard((), || take(part));
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::thread::{self, ThreadId};

    use base::game_build::Version;
    use engine::patch::{Image, code};

    use super::*;

    /// What was given back, with its length, and where.
    static GIVEN: Mutex<Vec<(usize, usize, ThreadId)>> = Mutex::new(Vec::new());
    static TAKEN: Mutex<Vec<Part>> = Mutex::new(Vec::new());

    /// The start of the row the feature fails on.
    const FAILS: usize = 13;

    unsafe extern "system-unwind" fn let_go(row: *mut [usize; 3]) {
        // SAFETY: the row of the part that is dropped.
        let [start, end, _] = unsafe { row.read() };
        note(start, end);
    }

    unsafe extern "system-unwind" fn free(memory: usize, len: usize) {
        // the game's heap writes over what it gets back
        // SAFETY: a block of the test's own, which nobody reads any more.
        unsafe { word(memory).write(0xDDDD) };
        note(memory, len);
    }

    fn note(what: usize, len: usize) {
        let row = (what, len, thread::current().id());
        GIVEN.lock().unwrap().push(row);
    }

    fn given() -> Vec<(usize, usize, ThreadId)> {
        std::mem::take(&mut *GIVEN.lock().unwrap())
    }

    /// The head of a chain and its blocks, laid out as the game's.
    fn chain(blocks: usize) -> Vec<[usize; 4]> {
        let mut all = vec![[0; 4]; blocks + 1];
        let at: Vec<_> = all
            .iter()
            .map(|one| ptr::from_ref(one).expose_provenance())
            .collect();
        for (index, one) in all.iter_mut().enumerate() {
            // the last goes round to the head
            one[0] = at[(index + 1) % at.len()];
            one[1] = at[(index + blocks) % at.len()];
        }
        all
    }

    fn hand_chain(chain: &mut [[usize; 4]]) -> Vec<usize> {
        let at = chain
            .iter_mut()
            .map(|one| ptr::from_mut(one).expose_provenance());
        let at: Vec<_> = at.collect();
        // SAFETY: a chain laid out as the game's, and stand ins for its functions.
        unsafe { on_chain(at[0]) };
        at
    }

    fn hand_row(mut row: [usize; 3]) {
        // SAFETY: a row laid out as the game's, and a stand in for its function.
        unsafe { on_row(&raw mut row) };
        assert_eq!(row, [0; 3], "the game finds it empty");
    }

    #[test]
    fn each_part_is_given_back_where_the_feature_drops_it() {
        let game = thread::current().id();
        let own = Own { let_go, free };
        HANDED
            .set((own, |part| {
                if let What::Animations([FAILS, ..]) = part.what {
                    panic!("the mod's own work failed");
                }
                TAKEN.lock().unwrap().push(part);
            }))
            .unwrap();
        assert!(matches!(install(drop), Err(InstallError::AlreadyInstalled)));

        hand_row([1, 2, 3]);
        let mut long = chain(3);
        let long = hand_chain(&mut long);
        let mut none = chain(0);
        let none = hand_chain(&mut none);
        // an empty row is nothing to hand over
        hand_row([0; 3]);
        assert_eq!(given(), []);
        assert_eq!(TAKEN.lock().unwrap().len(), 3);

        // one the feature fails on goes right there
        hand_row([FAILS, 14, 15]);
        assert_eq!(given(), [(FAILS, 14, game)]);

        let taken = std::mem::take(&mut *TAKEN.lock().unwrap());
        let aside = thread::spawn(move || {
            drop(taken);
            thread::current().id()
        });
        let aside = aside.join().unwrap();
        assert_ne!(aside, game);
        let block = |at: usize| (at, BLOCK_LEN, aside);
        assert_eq!(
            given(),
            [
                (1, 2, aside),
                block(long[1]),
                block(long[2]),
                block(long[3]),
                block(long[0]),
                block(none[0]),
            ]
        );
    }

    #[test]
    fn the_call_takes_the_place_of_all_the_giving_back() {
        let car = Places::of(Version::V0_10_2).unwrap();
        let own = &car.chain_bytes[car.chain_at..];
        let with = code::in_place_of(own, &[0xE8, 1, 2, 3, 4]).unwrap();
        assert_eq!(with.len(), 64);
        assert_eq!(with[..5], [0xE8, 1, 2, 3, 4]);
    }

    /// The copies the game's own code makes, each by the numbers of the place
    /// it goes to and of the car it takes, in the order they come.
    static COPIES: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

    const CAR: usize = 0x46F0;
    const FIRST_CAR: usize = 0x10_0000;

    unsafe extern "system-unwind" fn copy(to: usize, from: usize) {
        let number = |at: usize| (at - FIRST_CAR) / CAR;
        COPIES.lock().unwrap().push((number(to), number(from)));
    }

    /// The game's code for the gap with its call sent to the stand in above,
    /// as a function of the row's object and the car's number.
    fn closing(gap: &[u8]) -> Cave {
        const CALL: usize = 43;
        const END: usize = 67;
        // from where it reads the row's end to the last jump, which leads to the way out
        let mut code = [
            // four pushes, sub rsp,28h, mov rbp,rcx, mov edi,edx
            &[0x53, 0x56, 0x57, 0x55, 0x48, 0x83, 0xEC, 0x28][..],
            &[0x48, 0x8B, 0xE9, 0x8B, 0xFA],
            &gap[7..END],
            // add rsp,28h, four pops, ret
            &[0x48, 0x83, 0xC4, 0x28, 0x5D, 0x5F, 0x5E, 0x5B, 0xC3],
        ]
        .concat();
        let call = 13 + CALL - 7;
        assert_eq!(code[call], 0xE8);
        let way = i32::try_from(code.len() - call - 5).unwrap();
        code[call + 1..call + 5].copy_from_slice(&way.to_le_bytes());
        code.extend(code::jump(copy as *const () as usize));
        Cave::with(Image::main().unwrap(), &code).unwrap()
    }

    #[test]
    fn the_row_of_cars_is_closed_with_one_copy() {
        type Close = unsafe extern "system" fn(row: *const [usize; 7], number: u32);
        let car = Places::of(Version::V0_10_2).unwrap();
        let mut ours = car.gap.bytes.to_vec();
        ours[car.gap.at..][..car.gap.len].copy_from_slice(&car.last_fills_gap);
        let [own, ours] = [car.gap.bytes, &ours].map(closing);
        let copies = |code: &Cave, cars: usize, number: usize| {
            // SAFETY: the code above, which takes these two and keeps what it has to.
            let close = unsafe { std::mem::transmute::<usize, Close>(code.address()) };
            // the start lies at 28h of the object and the end at 30h
            let mut row = [0; 7];
            [row[5], row[6]] = [FIRST_CAR, FIRST_CAR + cars * CAR];
            // SAFETY: as above, with an object of the test's own.
            unsafe { close(&raw const row, u32::try_from(number).unwrap()) };
            std::mem::take(&mut *COPIES.lock().unwrap())
        };
        for cars in 1..=25 {
            for number in 0..cars {
                // the game moves each car behind the gap one place down
                let each: Vec<_> = (number + 1..cars).map(|car| (car - 1, car)).collect();
                assert_eq!(copies(&own, cars, number), each);
                // and the mod the last one alone
                let last: Vec<_> = (number + 1 < cars)
                    .then_some((number, cars - 1))
                    .into_iter()
                    .collect();
                assert_eq!(copies(&ours, cars, number), last, "{number} of {cars}");
            }
        }
    }

    #[test]
    fn a_program_whose_bytes_differ_is_left_alone() {
        // the test's own program has none of the game's code
        let car = Places::of(Version::V0_10_2).unwrap();
        assert!(matches!(
            Image::main().unwrap().check(&car.runs()),
            Err(PatchError::BytesDiffer { rva }) if rva == car.animations
        ));
    }
}
