# Architecture

ACEvoPerf is a DLL that runs inside the game's process and changes the game's code in memory while it runs. On disk it replaces one file of the game, `dstorage.dll`, and adds one folder, `acevoperf`.

## How it starts

1. The game loads `dstorage.dll`, which normally is Microsoft's and only hands calls on to the game's `dstoragecore.dll`. The mod has its own in that place, the crate `loader`. At the first call it looks for `acevoperf\acevoperf.dll` beside the game's exe. If the mod is there it gets the calls, and if not they go to `dstoragecore.dll` as they always did. That is why deleting the folder is a full uninstall.
2. The first call that reaches `acevoperf.dll` starts the mod. Neither DLL does anything in `DllMain`, since Windows holds a lock there that a start like this must not wait on.
3. The start opens the log, finds out which version of the game runs, reads the settings and starts every fix that is on. Then it loads the game's own DirectStorage and starts the few fixes that set that up. After that, every DirectStorage call goes on to the game's own.
4. When the game exits, each fix writes a line on what it did this session.

All of this is in `crates/acevoperf/src/lib.rs`. If the start fails somewhere, the calls still reach the game's DirectStorage and the game runs without the mod.

## The crates

| Crate | What it is |
|---|---|
| `loader` | The small `dstorage.dll` the game loads |
| `acevoperf` | The mod itself, with the one list of all fixes and the settings file |
| `features/*` | The fixes, in six groups by what they are about: `loading`, `terrain`, `textures`, `vram`, `rendering` and `physics` |
| `game` | What more than one fix knows of the game, such as which version runs and where a frame ends |
| `engine` | What knows nothing of the game, for changing code while it runs, reading memory, and calling Windows and Direct3D |
| `base` | The log, the known game versions and other plain parts everything shares |
| `lab` | The recorders and test keys, only in test builds |
| `tools` | The command line tool |
| `version-info` | Gives both DLLs the version Windows shows in their properties |
| `xtask` | The build command |

The mod uses the fixes, the fixes use `game`, `engine` and `base`, and never the other way round. A fix never uses another fix. What two fixes of one group share is in that group's `shared.rs`, and what two groups share is in `game`.

`crates/acevoperf/tests/layout.rs` holds the list of what each crate may use and where `unsafe` may stand. It fails the tests for anything that is not on it.

## Changing the game's code

Everything goes through `engine::patch`. No fix writes to the game's memory in any other way.

- **`Image`** is the exe as it is loaded. Its `check` compares the bytes at a list of places with the ones the fix expects.
- **`CallSpot`, `CodeSpot` and `Thunk`** are the three kinds of places a fix can take over. The first is a call the game makes, the second a few instructions, the third a jump on the way to a function.
- **`Cave`** is a small piece of memory near the exe with code of the mod in it. A normal call only reaches 2 GB far, and the mod's DLL can lie further away than that.
- **The register** remembers every place the mod has written to and refuses a second write there, so two fixes can never undo each other without anyone noticing. `chain_call` is the one way to stand in front of a call another fix already has.

A fix always goes through the same steps. It asks which version of the game runs, takes the table for that version, checks all bytes, and only then writes. If one byte is off, nothing is written.

## When something does not fit

The mod gives way to the game wherever it is not sure.

| What happens | What the mod does |
|---|---|
| It does not know this version of the game | Every fix stays off and the game runs as if the mod was not there. A message tells the player once |
| The bytes at one place are not the expected ones | That fix stays off and says so in the log. All others run |
| Code of the mod panics inside a call from the game | `engine::guard` catches it and the game gets the answer it would have had on its own |
| A line in the settings file has a mistake | That line is skipped, the rest counts, and a message names the line |

The third one only works because panics unwind. So `panic = "abort"` must never be set.

## Threads

The game calls into the mod from many of its threads, often at the same time. So a function the game calls answers at once and does a small, fixed amount of work. It never waits on a lock that the game may hold. What several threads share is an atomic or something else that is safe to use from all of them.

Longer work goes to a thread of the mod's own. Those are plain `std` threads, and there is no async runtime.

## The list of fixes, the settings and the log

`GROUPS` in `crates/acevoperf/src/fixes.rs` is the only list of all fixes. The settings file, the start and the summary at the end all go by it. Each fix can be switched off by itself and has to work with or without any other, so there is no wrong combination of settings.

A line in the log has the time, how much it matters, which part wrote it and what it says.

```text
[20:15:03.120] info [mod] ACEvoPerf 0.5.0, built from commit 1a2b3c4
```

The user name, the computer name and the profile folder are taken out of every line before it is written, in `base::scrub`. The log of the last launch is kept as `acevoperf.previous.log`.

## Versions

**The game's.** `Version` in `crates/base/src/game_build.rs` has every version of the game the mod knows, told apart by the build stamp in the header of its exe. Every table of places answers for each of them. So once you add a version there, the build stops at every table that still needs an answer.

**The mod's.** It is one line, `version` in the `Cargo.toml` at the root. The log, the name of the zip and the properties of both DLLs show it. It ends in `-dev` until the commit that makes the release, and that commit needs its entry on top of `CHANGELOG.md`.

## Test builds

A test build has the crate `lab` in it, behind the feature `diag`. It records what the game and the mod do, and has a few keys to test with. The fixes know nothing of it. Some of them count things in `base::events`, which `lab` reads. A player's build has none of this.

[Building and testing](building-and-testing.md) says how to use it.
