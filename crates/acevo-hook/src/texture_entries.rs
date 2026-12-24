//! The card's list of textures and buffers, at each known build's own spots.
//! Shaders find an entry by its number. The game gives a number back once
//! the card is done with the frame that let go of it, and leaves the entry
//! standing. Here a feature hears of each number first and may empty its
//! entry, through the two functions the game itself fills the list with.

use std::sync::OnceLock;

use acevo_sys::game::{self, layout};

use crate::guard::guard;
use crate::patch::{Cave, Image, PatchError, code, redirect_call};

/// The numbers the game hands out for textures and buffers, as they start.
#[repr(C)]
struct Numbers {
    first: u32,
    unused: u32,
    count: u64,
}

/// The game's own giving back. It may throw, and an exception of its own
/// passes through the mod's frame to the game's handler.
type GiveBack = unsafe extern "system-unwind" fn(numbers: *const Numbers, number: i64);

/// The game's own writing of one empty entry into its copy of the list.
type Empty = unsafe extern "system" fn(copy: *const usize, card: usize, number: u32, kind: u32);

/// The game's own handing on of entries from its copy to the card's list.
type HandOn = unsafe extern "system" fn(streaming: *const usize, first: u32, count: u32);

/// What a feature does with each number, on the game's own thread, so it
/// answers at once.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub given_back: fn(&GivenBack),
}

struct Installed {
    give_back: GiveBack,
    empty: Empty,
    hand_on: HandOn,
    policy: Policy,
}

/// Set before any call reaches the mod.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Who else wants to hear of each number, for a development build.
static WATCHER: OnceLock<fn(u32)> = OnceLock::new();

/// Why the entries are left as the game has them.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("the game's exe was not found in the process")]
    NoImage,
    #[error("the exe's build stamp could not be read")]
    NoStamp,
    #[error("the exe's build stamp is {0:#010X}, not a build whose patch spots the mod knows")]
    OtherBuild(u32),
    #[error("the mod does not know where {0} gives a texture's number back")]
    NotOnThisBuild(&'static str),
    #[error("the texture entries are already watched")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// A number the game is about to give back.
pub struct GivenBack {
    installed: &'static Installed,
    /// The game's streaming object, which holds the numbers and starts with
    /// a pointer.
    streaming: *const usize,
    /// The entry's place in the whole list.
    place: u32,
    /// The number shaders find the entry by.
    pub number: u32,
    /// The game's count of frames.
    pub frame: u32,
}

impl GivenBack {
    /// Reads what the game gives back, or nothing where the number is none
    /// of the list's.
    ///
    /// # Safety
    ///
    /// `numbers` is the game's own object inside its streaming object, both
    /// alive for the call.
    unsafe fn read(
        installed: &'static Installed,
        numbers: *const Numbers,
        place: i64,
    ) -> Option<GivenBack> {
        // SAFETY: the caller answers for the object, whose layout the bytes checked at the install name.
        let range = unsafe { numbers.read() };
        let place = u32::try_from(place).ok()?;
        let number = place.checked_sub(range.first)?;
        if u64::from(number) >= range.count {
            return None;
        }
        let streaming = numbers
            .cast::<usize>()
            .wrapping_byte_sub(layout::STREAMING_ENTRIES);
        let counter = streaming
            .wrapping_byte_add(layout::FRAME_COUNTER_POINTER)
            .cast::<*const u32>();
        // SAFETY: the numbers lie at a fixed place in the streaming object, so this is its pointer to the frame counter.
        let counter = unsafe { counter.read() };
        // SAFETY: the counter lives as long as the streaming object, and the game counted it up on this thread before it gives back the first number.
        let frame = unsafe { counter.read_volatile() };
        Some(GivenBack {
            installed,
            streaming,
            place,
            number,
            frame,
        })
    }

    /// Writes an empty entry in the number's place, as the game does for
    /// every number when its renderer starts.
    pub fn empty(&self) {
        let card = self.streaming.wrapping_byte_add(layout::STREAMING_CARD);
        // SAFETY: the streaming object starts with its pointer to the card, and `read` answered for the object.
        let card = unsafe { card.read() };
        let copy = self
            .streaming
            .wrapping_byte_add(layout::STREAMING_ENTRIES_COPY);
        // SAFETY: the game's own function with the arguments it passes itself at the spot whose bytes were checked, and the place lies in the list.
        unsafe { (self.installed.empty)(copy, card, self.place, game::EMPTY_ENTRY_KIND) };
        // SAFETY: as above, for the one entry just written.
        unsafe { (self.installed.hand_on)(self.streaming, self.place, 1) };
    }
}

/// Checks the build and every byte, then tells `policy` of each number
/// before the game gives it back.
pub fn install(policy: Policy) -> Result<(), InstallError> {
    // the first install changed the bytes checked below
    if INSTALLED.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    let image = Image::main().ok_or(InstallError::NoImage)?;
    let stamp = image.stamp().ok_or(InstallError::NoStamp)?;
    let build = game::build(stamp).ok_or(InstallError::OtherBuild(stamp))?;
    let entries = build
        .texture_entries
        .as_ref()
        .ok_or(InstallError::NotOnThisBuild(build.name))?;
    let spots = [&entries.give_back, &entries.empty, &entries.hand_on];
    image.check(&spots.map(|spot| (spot.run, spot.bytes)))?;
    let give_back = image
        .address(entries.give_back.thunk)
        .ok_or(PatchError::OutOfReach)?;
    let empty = image
        .address(entries.empty.thunk)
        .ok_or(PatchError::OutOfReach)?;
    let hand_on = image
        .address(entries.hand_on.thunk)
        .ok_or(PatchError::OutOfReach)?;
    let installed = Installed {
        // SAFETY: the thunk goes to the game's function that gives a number back, and the bytes checked before its call show both arguments.
        give_back: unsafe { std::mem::transmute::<usize, GiveBack>(give_back) },
        // SAFETY: the thunk goes to the game's function that writes an empty entry, and the bytes checked before its call show all four arguments.
        empty: unsafe { std::mem::transmute::<usize, Empty>(empty) },
        // SAFETY: the thunk goes to the game's function that hands entries on, and the bytes checked before its call show all three arguments.
        hand_on: unsafe { std::mem::transmute::<usize, HandOn>(hand_on) },
        policy,
    };
    if INSTALLED.set(installed).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let cave = Cave::reserve(image, code::JUMP_LEN)?;
    let ours: GiveBack = on_give_back;
    cave.fill(&code::jump(ours as usize))?;
    let call = entries
        .give_back
        .run
        .checked_add(entries.give_back.call_at)
        .ok_or(PatchError::OutOfReach)?;
    redirect_call(image, call, entries.give_back.thunk, cave.address())?;
    Ok(())
}

/// Tells `watcher` of each number too, after the feature. Answers whether it
/// is the first to ask.
pub fn watch(watcher: fn(u32)) -> bool {
    WATCHER.set(watcher).is_ok()
}

unsafe extern "system-unwind" fn on_give_back(numbers: *const Numbers, number: i64) {
    let Some(installed) = INSTALLED.get() else {
        return;
    };
    guard((), || {
        // SAFETY: the game's own argument, which its function reads right after this.
        let given = unsafe { GivenBack::read(installed, numbers, number) };
        if let Some(given) = given {
            (installed.policy.given_back)(&given);
            if let Some(watcher) = WATCHER.get() {
                watcher(given.number);
            }
        }
    });
    // SAFETY: the game's own function with the arguments the game passed.
    unsafe { (installed.give_back)(numbers, number) };
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// What the stand ins for the game's functions and the listeners were
    /// told, in order.
    #[derive(Debug, PartialEq, Eq)]
    enum Told {
        Feature { number: u32, frame: u32 },
        Empty(usize, usize, u32, u32),
        HandOn(usize, u32, u32),
        Watcher(u32),
        GiveBack(usize, i64),
    }

    static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

    fn tell(told: Told) {
        TOLD.lock().unwrap().push(told);
    }

    unsafe extern "system-unwind" fn give_back(numbers: *const Numbers, number: i64) {
        tell(Told::GiveBack(numbers.addr(), number));
    }

    unsafe extern "system" fn empty(copy: *const usize, card: usize, number: u32, kind: u32) {
        tell(Told::Empty(copy.addr(), card, number, kind));
    }

    unsafe extern "system" fn hand_on(streaming: *const usize, first: u32, count: u32) {
        tell(Told::HandOn(streaming.addr(), first, count));
    }

    /// The number the feature fails on.
    const FAILS: u32 = 13;

    fn given_back(given: &GivenBack) {
        tell(Told::Feature {
            number: given.number,
            frame: given.frame,
        });
        assert_ne!(given.number, FAILS, "the mod's own work failed");
        given.empty();
    }

    const FIRST: u32 = 0x9_4000;
    const COUNT: u32 = 0x6_0000;

    /// The game's streaming object with nothing in it but what is read here.
    fn streaming(card: usize, counter: *const u32) -> Vec<u64> {
        let words = (layout::FRAME_COUNTER_POINTER + 8).div_ceil(8);
        let mut object = vec![0_u64; words];
        let mut put = |at: usize, value: u64| object[at / 8] = value;
        put(layout::STREAMING_CARD, u64::try_from(card).unwrap());
        put(layout::STREAMING_ENTRIES, u64::from(FIRST));
        put(
            layout::STREAMING_ENTRIES + layout::ENTRIES_COUNT,
            u64::from(COUNT),
        );
        put(
            layout::FRAME_COUNTER_POINTER,
            u64::try_from(counter.expose_provenance()).unwrap(),
        );
        object
    }

    #[test]
    fn an_entry_is_emptied_before_its_number_is_given_back() {
        let installed = Installed {
            give_back,
            empty,
            hand_on,
            policy: Policy { given_back },
        };
        assert!(INSTALLED.set(installed).is_ok());
        assert!(watch(|number| tell(Told::Watcher(number))));
        assert!(!watch(|_| {}));
        assert!(matches!(
            install(Policy { given_back }),
            Err(InstallError::AlreadyInstalled)
        ));
        let cave = Cave::reserve(Image::main().unwrap(), code::JUMP_LEN).unwrap();
        let ours: GiveBack = on_give_back;
        cave.fill(&code::jump(ours as usize)).unwrap();
        // SAFETY: the cave jumps to a function of this type and lives as long as the process.
        let through = unsafe { std::mem::transmute::<usize, GiveBack>(cave.address()) };

        let counter = 77_u32;
        let object = streaming(0xCA4D, &raw const counter);
        let base = object.as_ptr();
        let numbers = base
            .wrapping_byte_add(layout::STREAMING_ENTRIES)
            .cast::<Numbers>();
        let give = |place: i64| {
            // SAFETY: the object above lives past the call and is laid out as the game's.
            unsafe { through(numbers, place) };
            std::mem::take(&mut *TOLD.lock().unwrap())
        };

        // the last number of the list and the first
        for number in [COUNT - 1, 0] {
            let place = FIRST + number;
            assert_eq!(
                give(i64::from(place)),
                [
                    Told::Feature { number, frame: 77 },
                    Told::Empty(
                        base.addr() + layout::STREAMING_ENTRIES_COPY,
                        0xCA4D,
                        place,
                        4
                    ),
                    Told::HandOn(base.addr(), place, 1),
                    Told::Watcher(number),
                    Told::GiveBack(numbers.addr(), i64::from(place)),
                ]
            );
        }
        // one past the list, one before it, and the game's own mark for none
        for place in [
            i64::from(FIRST + COUNT),
            i64::from(FIRST) - 1,
            -1,
            i64::from(u32::MAX) + 1 + i64::from(FIRST),
        ] {
            assert_eq!(give(place), [Told::GiveBack(numbers.addr(), place)]);
        }
        // the mod's own failure never keeps a number from the game
        let place = i64::from(FIRST + FAILS);
        assert_eq!(
            give(place),
            [
                Told::Feature {
                    number: FAILS,
                    frame: 77
                },
                Told::GiveBack(numbers.addr(), place)
            ]
        );
    }
}
