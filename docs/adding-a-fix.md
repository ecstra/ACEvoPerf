# Adding a fix

This page takes a small fix from nothing to a line in the settings file. The fix is made up. It lets the game do some thing only every second time.

Please open an issue before you write a lot of code. [CONTRIBUTING.md](../CONTRIBUTING.md#suggesting-a-fix) says what makes a good fix, and [Architecture](architecture.md) has the bigger picture.

## The files

A fix lives in the group it belongs to. It is one file, with a folder of the same name for the rest.

```text
crates/features/physics/src/
├── lib.rs              the list of the group's fixes
├── example_fix.rs      what it is for, its rule, how it starts
└── example_fix/
    ├── hook.rs         where it stands in the game, the only unsafe part
    └── places.rs       its places in the game, one table for each version
```

Keep what the fix decides out of `hook.rs`. A rule in plain code can be tested without the game, and a hook can't.

## The places

`places.rs` says where in the exe the fix gets in, and which bytes stand there. If you have a call, the bytes around it are enough to know it is the right one.

```rust
//! Where the game does the thing.

use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    /// The call that does it, `mov rcx,rsi` and `call`.
    pub thing: CallSpot,
}

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }
}

static V0_10_2: Places = Places {
    thing: CallSpot {
        run: 0x12_3456,
        bytes: &[
            0x48, 0x8B, 0xCE, // mov rcx,rsi
            0xE8, 0x22, 0x11, 0x00, 0x00, // call 124580h
        ],
        call_at: 3,
        thunk: 0x12_4580,
    },
};
```

- `run` is where the bytes start, counted from the start of the exe in memory.
- `call_at` is where the call starts in those bytes, and `thunk` is where it goes.
- List every version in the `match` and never use `_`. A new version then fails the build here, and nobody forgets to look at it.

Give the table a test that holds its numbers against each other. A typo shows up there and not in someone's game.

```rust
#[test]
fn the_call_goes_where_the_table_says() {
    for places in Version::ALL.into_iter().filter_map(Places::of) {
        assert_eq!(places.thing.goes_to(), Some(places.thing.thunk));
    }
}
```

## The hook

`hook.rs` checks the bytes, puts the mod in front of the call, and hands the call on.

```rust
//! Where the fix stands in the game.

#![expect(unsafe_code, reason = "the hook this fix has in the game")]

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use engine::guard::guard;
use engine::patch::PatchError;
use game::{Unknown, running};

use super::is_needed;
use super::places::Places;

/// The game's own function behind the call.
type Thing = unsafe extern "system" fn(world: usize);

/// Set before any call reaches the mod.
static THING: OnceLock<Thing> = OnceLock::new();
static TIMES: AtomicU32 = AtomicU32::new(0);

/// Why the game does the thing as it always did.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the mod does not know where {0} does the thing")]
    NotOnThisBuild(&'static str),
    #[error("the thing is already looked after")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

/// Checks the build and the bytes, then stands in front of the call.
// #[gamma::skip(reason = "only the game's own exe has the bytes this changes")]
pub fn install() -> Result<(), InstallError> {
    let (image, version) = running()?;
    let places = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    image.check(&[places.thing.place()])?;
    let own = image.at(places.thing.thunk)?;
    // SAFETY: the game's function takes the world alone, as the checked bytes hand it over.
    let own = unsafe { std::mem::transmute::<usize, Thing>(own) };
    if THING.set(own).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }
    let ours: Thing = on_thing;
    places.thing.go_to_ours(image, ours as usize)?;
    Ok(())
}

/// The game is about to do the thing.
unsafe extern "system" fn on_thing(world: usize) {
    let is_needed = guard(true, || is_needed(TIMES.fetch_add(1, Ordering::Relaxed)));
    if let Some(own) = THING.get().filter(|_| is_needed) {
        // SAFETY: the game's own argument, handed on to its own function.
        unsafe { own(world) };
    }
}
```

- **Everything the hook needs is set before the last line of `install`.** From then on the game can call it from any thread.
- **The mod's own work is inside `guard`,** with the answer that leaves the game alone as the fallback. Here that is `true`, so the thing gets done.
- **The game's own function is called outside of it,** so its errors go where they always went. If it may throw a C++ exception, both types need `extern "system-unwind"`.
- **Do as little as you can.** Take what you need and go. Longer work belongs on a thread of the mod's own.

## The fix itself

`example_fix.rs` starts it, has the rule and says in the log what happened.

```rust
//! What was wrong in the game, and what the fix does about it, in a few plain
//! sentences.

pub mod hook;
pub mod places;

use base::log::Feature;

const LOG: Feature = Feature::new("physics/example-fix");

pub fn install() {
    match hook::install() {
        Ok(()) => LOG.info("the game does the thing half as often"),
        Err(error) => LOG.warning(&format!("{error}, so the game does the thing as ever")),
    }
}

/// Every second time is one too many.
pub fn is_needed(time: u32) -> bool {
    time.is_multiple_of(2)
}
```

If the fix counts something worth knowing, add a `write_summary` that writes one line with it when the game exits.

## The list

Add `pub mod example_fix;` to the `lib.rs` of the group, and the fix to its group in `crates/acevoperf/src/fixes.rs`.

```rust
fix(
    "example-fix",
    "Does the thing half as often (more FPS)",
    Start::Alone(physics::example_fix::install),
    None,
),
```

The name is what games usually call such a thing. The text is what a player reads in `acevoperf.toml`. It says what the fix does and, in brackets, what the player gets, in less than 80 characters.

The settings file is made from this list. Run the tests, and the one that fails tells you what `crates/acevoperf/acevoperf.toml` has to say now.

## Trying it

1. Run the [checks](building-and-testing.md#checks).
2. Make a test build and start the game with it. The log has to say that the fix is in.
3. Measure it. [Building and testing](building-and-testing.md#measuring) says how, and how to have F6 switch your fix on and off while you drive.
4. Try what could break it. Leave to the menu and come back, change the graphics settings, load another track, play a replay.

The numbers in the code's comments come from one laptop with an RTX 3060 and 6 GB of VRAM at 1080p. Where a comment says the reference laptop, it means that one. A fix still has to work on every other machine.

## Shaders

A player's machine has no shader compiler, so a fix brings its shaders compiled. The source and the compiled file lie side by side, and a `.digests` file ties them together. A test fails if you change the source and forget to compile it, and prints the new lines for that file.

Tests that run a shader use the software graphics card that comes with Windows, so they work on any machine. They are in the fix's `shader/tests`.

## Taking a fix out

Delete its file and its folder, its line in the group's `lib.rs`, its entry in `fixes.rs` and its line in `acevoperf.toml`. Nothing else may need it, since no fix uses another. If the build or a test still complains, it names what is left, such as an entry in `gamma.toml`.

## A new version of the game

Add it to `Version` in `crates/base/src/game_build.rs`, with its build stamp and its name. The build then stops at every table. Answer with the new places, or with `None` where you don't have them yet. A fix with `None` stays off on that version and says so in the log, and all others run.
