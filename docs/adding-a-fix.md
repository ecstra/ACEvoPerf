# Adding a fix

As an example, this guide adds a fix called `cheaper-birds` to the `rendering` group. The fix hooks the function that updates the birds and skips every second call. The function and its address are made up. The guide assumes that you have already found the code you want to change in the game's exe.

If you plan to submit your fix, [open an issue](../CONTRIBUTING.md#suggest-a-fix) before you start.

## Create the files

```text
crates/features/rendering/src/
├── cheaper_birds.rs
└── cheaper_birds/
    ├── hook.rs
    ├── places.rs
    └── rule.rs
```

Only `hook.rs` may contain `unsafe` code. Put the logic in `rule.rs` so that you can test it on its own.

`cheaper_birds.rs` installs the hook and logs the result.

```rust
//! Updates the birds on every second call. The game updates them far more
//! often than anyone can see.

pub mod hook;
pub mod places;
mod rule;

use base::log::Feature;

const LOG: Feature = Feature::new("rendering/cheaper-birds");

pub fn install() {
    match hook::install() {
        Ok(()) => LOG.info("birds are updated on every second call"),
        Err(error) => LOG.warning(&format!("{error}, so birds are updated on every call")),
    }
}
```

`rule.rs` decides which calls to skip.

```rust
/// Whether the birds are updated on this call.
pub(super) fn is_due(call: u32) -> bool {
    call.is_multiple_of(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_second_call_is_skipped() {
        let due: Vec<_> = (0..4).map(is_due).collect();
        assert_eq!(due, [true, false, true, false]);
    }
}
```

## Add the addresses

`places.rs` has a table for each game version the fix supports and returns `None` for the others.

```rust
use base::game_build::Version;
use engine::patch::CallSpot;

pub struct Places {
    pub update_birds: CallSpot,
}

impl Places {
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }
}

static V0_10_2: Places = Places {
    update_birds: CallSpot {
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

`run` is the address of the first byte, relative to the image base. `call_at` is the offset of the call within `bytes`, and `thunk` is the address it calls. Include at least one instruction before the call, which makes it less likely that the check matches the wrong code.

List every version in the `match` instead of using `_`. When a version is added, the compiler then shows you every table to update.

Add a test that decodes the call and checks that it goes to `thunk`. It catches typos in the table.

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_call_goes_to_the_thunk() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            let call = places.update_birds;
            assert_eq!(call.goes_to(), Some(call.thunk));
        }
    }
}
```

## Write the hook

This goes into `hook.rs`. The `gamma::skip` comment is explained under [Checks](building-and-testing.md#checks).

```rust
#![expect(unsafe_code, reason = "hooks a function of the game")]

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use engine::guard::guard;
use engine::patch::PatchError;
use game::{Unknown, running};

use super::places::Places;
use super::rule::is_due;

type UpdateBirds = unsafe extern "system" fn(world: usize);

static ORIGINAL: OnceLock<UpdateBirds> = OnceLock::new();
static CALLS: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error(transparent)]
    Game(#[from] Unknown),
    #[error("the address of the bird update is not known for {0}")]
    NotOnThisBuild(&'static str),
    #[error("the bird update is already hooked")]
    AlreadyInstalled,
    #[error(transparent)]
    Patch(#[from] PatchError),
}

// #[gamma::skip(reason = "needs the game's exe")]
pub fn install() -> Result<(), InstallError> {
    let (image, version) = running()?;
    let places = Places::of(version).ok_or(InstallError::NotOnThisBuild(version.name()))?;
    let call = places.update_birds;
    image.check(&[call.place()])?;

    let original = image.at(call.thunk)?;
    // SAFETY: the checked call passes one pointer and ignores the result.
    let original = unsafe { std::mem::transmute::<usize, UpdateBirds>(original) };
    if ORIGINAL.set(original).is_err() {
        return Err(InstallError::AlreadyInstalled);
    }

    let hook: UpdateBirds = on_update_birds;
    call.go_to_ours(image, hook as usize)?;
    Ok(())
}

unsafe extern "system" fn on_update_birds(world: usize) {
    let due = guard(true, || is_due(CALLS.fetch_add(1, Ordering::Relaxed)));
    if let Some(original) = ORIGINAL.get().filter(|_| due) {
        // SAFETY: the argument comes from the game and goes to its own function.
        unsafe { original(world) };
    }
}
```

Set up everything the hook needs before you patch the call. The game can call the hook as soon as the patch is written.

Call the original function outside `guard`, which is only for the mod's own code. If the original can throw C++ exceptions, declare the hook and the `UpdateBirds` type as `extern "system-unwind"`.

You can test the hook without the game by storing a function of your own in `ORIGINAL`.

```rust
#[cfg(test)]
mod tests {
    use super::*;

    static UPDATES: AtomicU32 = AtomicU32::new(0);

    unsafe extern "system" fn count(_world: usize) {
        UPDATES.fetch_add(1, Ordering::Relaxed);
    }

    #[test]
    fn four_calls_make_two_updates() {
        ORIGINAL.set(count).unwrap();
        for _ in 0..4 {
            // SAFETY: `count` ignores its argument.
            unsafe { on_update_birds(0) };
        }
        assert_eq!(UPDATES.load(Ordering::Relaxed), 2);
    }
}
```

## Register the fix

Add `pub mod cheaper_birds;` to `crates/features/rendering/src/lib.rs`, then add an entry to the `rendering` group in `crates/acevoperf/src/fixes.rs`.

```rust
fix(
    "cheaper-birds",
    "Updates birds less often (more FPS)",
    Start::Alone(rendering::cheaper_birds::install),
    None,
),
```

Players see the description in `acevoperf.toml`. Keep it under 80 characters. The last argument is an optional function that logs statistics when the game exits.

`Start::Alone` takes an install function without arguments. Use `Start::With` if yours needs the game's folder, and `Start::AtTheCore` if it configures DirectStorage.

Run the tests. One of them fails and prints what `crates/acevoperf/acevoperf.toml` has to contain.

## Try it in the game

Install a [test build](building-and-testing.md#test-builds) and check `acevoperf.log` for the line your fix writes. Then drive for a while, change the graphics settings, go back to the menu, load another track and watch a replay.

## Shaders

Shaders are in the fix's folder. Commit both the HLSL source and the compiled DXIL. The mod loads the DXIL because players don't have a shader compiler.

`dxc` comes with the Windows SDK. For a shader with a single entry point, run

```bash
dxc -T cs_6_5 -E main -O3 -Qstrip_debug -Fo name.dxil name.hlsl
```

Compile a shader with several entry points once for each of them. If a shader also needs a define, its comments say so.

A `.digests` file has a hash of each source file and each compiled shader. A test checks the files against it and prints the new hashes if they differ.

Shader tests run on WARP, the software renderer included in Windows. They need a `[[test]]` entry in the group's `Cargo.toml`, because Cargo doesn't look for tests in `src/<fix>/shader/tests`.

## Remove a fix

Delete the fix's file and folder, its line in the group's `lib.rs`, its entry in `fixes.rs` and its line in `acevoperf.toml`. Then remove any mention of it from `gamma.toml` and the group's `Cargo.toml`. If `lab` or a test still uses the fix, `cargo test --workspace` shows you where.
