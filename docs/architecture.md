# Architecture

ACEvoPerf runs inside the game's process and patches the game's code in memory. This page explains how the mod is loaded and how its code is organised.

## Startup

The game uses DirectStorage, which it loads through `dstorage.dll`. ACEvoPerf replaces that file with a small proxy, built from `crates/loader`. On the first DirectStorage call the proxy loads `acevoperf\acevoperf.dll` and forwards all calls to it. If the `acevoperf` folder is missing, the proxy forwards them straight to the game's `dstoragecore.dll`, as Microsoft's `dstorage.dll` does.

`acevoperf.dll` sets itself up during that first call, because installing hooks from `DllMain` could deadlock on the loader lock. It opens the log, identifies the game version, reads `acevoperf.toml` and installs every enabled fix. Then it passes the call on to `dstoragecore.dll`. The code is in `crates/acevoperf/src/lib.rs`.

If the setup panics, DirectStorage calls are still forwarded and the game keeps running.

## Crates

| Crate | Contents |
|---|---|
| `loader` | The `dstorage.dll` proxy |
| `acevoperf` | The mod's DLL, the list of fixes and the settings file |
| `features/*` | The fixes, grouped into `loading`, `terrain`, `textures`, `vram`, `rendering` and `physics` |
| `game` | Hooks and game structures used by more than one group of fixes |
| `engine` | Patching, memory access, and wrappers for Windows and Direct3D 12 |
| `base` | Logging, supported game versions and other code that doesn't call Windows |
| `lab` | Recorders and keyboard shortcuts for test builds |
| `tools` | `acevo-tools`, the command line tool that reads recordings |
| `version-info` | Version resource for both DLLs |
| `xtask` | Build and packaging commands |

Fixes can depend on `game`, `engine` and `base`. They can't depend on each other. Code shared within a group goes into the group's `shared` module. Code shared between groups goes into `game`, or into `engine` if it has nothing to do with the game.

`crates/acevoperf/tests/layout.rs` enforces these rules and lists the modules that may contain `unsafe` code.

## Patching

`engine::patch` has a type for each kind of code a fix can hook. `CallSpot` is a call instruction, `CodeSpot` is a run of instructions, and `Thunk` is a jump to a function. Each stores the address and the bytes the mod expects there. A fix has to compare those bytes with the running game before it writes anything.

The game reaches a hook through a `Cave`, a small block of executable memory close enough to the exe for a 32-bit relative call.

`engine::patch` remembers which addresses have been patched and returns an error when a second fix tries to patch the same one. To add a hook in front of an existing one, use `chain_call`. Functions the game imports from other DLLs are redirected with `engine::import_calls`.

## Game versions

Addresses change with every build of the game. `Version` in `crates/base/src/game_build.rs` lists the supported builds and identifies them by the timestamp in the exe header. Fixes keep their addresses in `places.rs`, with one table for each version.

On an unsupported version the mod installs no fixes and tells the player once. If a fix finds unexpected bytes on a supported version, it logs a warning and stays off, and so does every other fix that needs the same hook.

To support a new build, add it to `Version` and to `Version::ALL`. The build then fails at every `match` that doesn't list it. Return `None` for a fix you haven't updated yet. A few tables are needed by every version and don't accept `None`.

## Hooks

The game calls hooks from several threads, so any state they share has to be thread safe. Keep hooks short, and never block on a lock the game might hold. Move slow work to a separate thread.

In every hook, wrap the mod's own code in `engine::guard::guard`. It catches panics before they reach the game and returns the fallback value you pass in. This relies on unwinding, so the release profile can't use `panic = "abort"`.

## Settings

`GROUPS` in `crates/acevoperf/src/fixes.rs` lists every fix with its name, description and install function. `acevoperf.toml` has one line for each entry, and a test keeps the two in sync.

Players can turn off any fix, so each one has to work no matter which others are enabled. Lines in the settings file that the mod can't read are skipped and shown to the player in a message box at startup.

## Log

The mod writes `acevoperf.log` to its folder and keeps the previous one as `acevoperf.previous.log`. User names, the computer name and the path of the user's profile folder are removed from every line, so players can attach the file to a public issue.
