# Contributing

Thanks for wanting to help. ACEvoPerf runs inside the game's own process, so a small slip can crash someone's race. Most of what follows is there to stop that.

## Reporting a problem

Open an [issue](https://github.com/ecstra/ACEvoPerf/issues) and tell me:

- your graphics card, processor, RAM and resolution
- your graphics settings, and whether you play in VR or on triple screens
- the version of the mod and of the game
- where it happened, and what you saw before and after
- your fps with and without the mod, if it is about speed

You can attach `acevoperf.log` from the folder `acevoperf` in the game's. The mod keeps your user name and your folders out of it.

If you know that the game does the same without the mod, say so. Then it is one for Kunos.

## Suggesting a fix

Talk to me in an issue before you write a lot of code. I may already be on it, or have tried it and thrown it out.

A fix has a good chance if it

- helps on any card, at any resolution and any setting, and not on one machine alone
- looks the same as the game does without it, since nobody should notice the mod but for the speed
- is something a player cannot get by changing a setting in the menu
- comes with numbers from before and after

## Building

You need Windows, the [Rust toolchain](https://rustup.rs) and the Visual Studio build tools for C++. The right version of Rust installs itself on the first build.

```bash
cargo xtask zip
```

That builds the mod and packs the zip a player gets, and prints where it is. The files lie beside it in `target/xtask/player`, the way they go into the game's folder. Close the game and copy them there. To get rid of the mod, delete the folder `acevoperf`.

A build with the recorders and test keys in it, which a player never gets, has a word of its own.

```bash
cargo xtask test-build
```

## Measuring

A launch of the test build leaves a folder in `%LOCALAPPDATA%\ACEvoPerf\sessions` with everything it recorded. One tool reads it.

```bash
cargo tools drive SESSION
```

| Command | What it tells you |
|---|---|
| `drive` | One drive in short, with the frame rate, the slow frames, the memory and what the graphics card spends a frame on |
| `compare` | Two drives at the same places, and which steps changed the most |
| `turns` | What the fix under test does, from the turns with it and without it |
| `hitches` | Each long frame and what took longer in it than usual |
| `loads` | How long the start, each load and each way out of a pause took |
| `cars` | Whether the physics keeps up and the player's car jumps |
| `replay` | Two passes of the same replay, by speed and by picture |

`cargo tools help` has the rest, for the game's package, textures, settings and exe, for frames captured with PIX, and for a game that hangs. Set `ACEVO_GAME_DIR` to your game folder for those, or hand it over with `--game`.

The test build has four keys, each together with Ctrl and Shift. A sound says that one has started or ended.

- F6 holds the fix under test against the game's own way. In a drive the two take turns. In a replay you get pictures of the same moments too.
- F7 plays a replay from its start, once for its speed and once for its pictures. Don't touch the game until the last sound.
- F8 jumps about in a replay, to see that nothing breaks.
- F9 saves the drive as a replay.

`put_under_test` in `crates/lab/src/bench.rs` says which fix F6 tests.

## How the code is laid out

| Crate | What it is |
|---|---|
| `loader` | The small `dstorage.dll` the game loads. It hands the game's calls to the mod, or to the game's own DirectStorage where the mod is not there |
| `acevoperf` | The mod, `acevoperf.dll`, with the one list of all fixes and the settings file |
| `crates/features/*` | The fixes, in six groups by what they are about: `loading`, `terrain`, `textures`, `vram`, `rendering` and `physics` |
| `game` | What more than one fix knows of the game, such as which version runs and where a frame ends |
| `engine` | What knows nothing of the game, for changing code while it runs, reading memory, and calling Windows and Direct3D |
| `base` | The log and the other plain parts everything shares |
| `lab` | The recorders and test keys, only in test builds |
| `tools` | The command line tool |
| `version-info` | What gives both DLLs the version Windows shows in their properties, only while they are built |
| `xtask` | The build command above |

A fix is one file in the `src` of its group, with a folder of the same name for the rest of it.

- `hook.rs` is where it gets into the game, and the only part with unsafe code.
- `places.rs` has the addresses and bytes it needs, one table for each version of the game.
- Everything else is its rules, in plain code a test can run without the game.

Delete the file, the folder and its lines in `lib.rs` and `crates/acevoperf/src/fixes.rs`, and the fix is gone. No fix uses another. What two fixes of a group share lies in that group's `shared.rs`, and a test holds everyone to that.

Every change to the game's code goes through `engine::patch`. It checks the bytes first and refuses a place another fix has already changed.

The version of the mod is one line, `version` in `Cargo.toml`. The log, the name of the zip and the properties of both DLLs show it. It ends in `-dev` until the commit that makes the release, and that one needs its entry on top of `CHANGELOG.md`.

For a new version of the game, add it to `Version` in `crates/base/src/game_build.rs`. The build then stops at every table that needs an answer for it.

Every fix has a line in `acevoperf.toml`, so a player can turn it off by itself, and it has to run with or without any other. The file is made from the list in `fixes.rs`, and a test tells you what it has to read. Give a fix the name games usually have for it, and say what it does and what a player gets in one short line.

Most numbers in the comments were measured on one laptop with an RTX 3060 and 6 GB of video memory, at 1080p. Where a comment says the reference laptop, it means that one.

## Rules for code inside the game

- Check the version of the game and the exact bytes before you change anything. If either is off, write one line to the log and leave the game alone.
- Whatever the game calls answers at once. It never waits for a lock the game may hold, and a panic falls back to what the game does on its own.
- Never find out whether memory is readable by reading it. Ask Windows.
- `unsafe` stays in `loader`, `engine`, `game` and the hooks, one operation to a block, each with a `SAFETY` comment that says why it holds.
- No `unwrap`, `expect` or indexing outside of tests.

## Before you open a pull request

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo deny --locked check
```

New behaviour needs a test, and a bug fix needs one that fails without it. I also run [cargo-gamma](https://crates.io/crates/cargo-gamma) over each change, which plants small bugs and looks whether a test notices. To run it over yours, commit it first, and put the branch you started from in the place of `main`.

```bash
git diff main | cargo gamma run --workspace --in-diff -
```

Where no test can ever notice a bug, a line `// #[gamma::skip(reason = "...")]` above the code says why.

Then start the game with your build, and say in the pull request what you tried, on which hardware, and what the log said. Keep it to one thing for each pull request.

Commit messages are one line that says what changed for the player or the code, and start with `added:`, `fixed:`, `improved:`, `updated:` or `removed:`.

Never add files from the game, logs of a session, or anything with a user name in it.

## Licence

ACEvoPerf 0.5 and later is under the [GPL version 3](LICENSE), with the extra permission in the [readme](README.md#licence). By sending a change you agree that it goes out under the same terms.
