# Building and testing

## Building

You need Windows, the [Rust toolchain](https://rustup.rs) and the Visual Studio build tools for C++. The right version of Rust installs itself on the first build.

```bash
cargo xtask zip
```

That builds the mod, packs the zip a player gets and prints where it is. The same files lie in `target/xtask/player`, the way they go into the game's folder.

To install it, close the game and copy those files into the game's folder, where `AssettoCorsaEVO.exe` is. To get rid of it, delete the folder `acevoperf` there.

## Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo deny --locked check
```

The last one needs `cargo install --locked cargo-deny`. It looks at the licences and known problems of all crates the mod uses.

Tests should notice when the code breaks. I check that with [cargo-gamma](https://crates.io/crates/cargo-gamma), which plants small bugs in a change and looks whether a test fails. To run it over yours, commit it first, and put the branch you started from in the place of `main`.

```bash
git diff main | cargo gamma run --workspace --in-diff -
```

Where no test can ever notice a bug, a line `// #[gamma::skip(reason = "...")]` above the code says why. Files that only talk to Windows or the game are listed in `gamma.toml`.

## The test build

```bash
cargo xtask test-build
```

It has recorders and test keys in it that a player never gets. The files are in `target/xtask/test-build` and go into the game's folder the same way.

Each launch leaves a folder in `%LOCALAPPDATA%\ACEvoPerf\sessions` with everything it recorded. They get big, so delete the old ones now and then. Never share one. It can hold the names of other players.

Four keys test something, each together with Ctrl and Shift. A sound says that one has started or ended.

| Key | What it does |
|---|---|
| F6 | Switches one fix on and off while you drive, by turns. In a replay it takes pictures of the same moments with and without it as well |
| F7 | Plays a replay from its start, once for its speed and once for its pictures. Don't touch the game until the last sound |
| F8 | Jumps about in a replay, to see that nothing breaks |
| F9 | Saves the drive as a replay |

F6 tests the fix that `put_under_test` in `crates/lab/src/bench.rs` names. Put yours there while you work on it.

## Measuring

One tool reads what a test build recorded. `SESSION` is the folder of that launch.

```bash
cargo tools drive SESSION
```

| Command | What it tells you |
|---|---|
| `drive` | One drive in short, with the frame rate, the slow frames, the memory and what the graphics card spends a frame on |
| `compare` | Two drives at the places both went the same way, and which steps changed the most |
| `turns` | What the fix under test does, from the turns with it and without it |
| `hitches` | Each long frame and what took longer in it than usual |
| `loads` | How long the start, each load and each way out of a pause took |
| `cars` | Whether the physics keeps up and the player's car jumps |
| `replay` | Two passes of the same replay, by speed and by picture |

`cargo tools help` lists the rest. The commands that read the game's files need `ACEVO_GAME_DIR` set to your game folder, or `--game` with it.

A few things make the numbers worth something.

- **Compare the same thing.** Same car, same route, same camera, same settings. The replay of a race shows the same cars every time, while the traffic of free roam is new each time.
- **Compare with the same build.** For the half without your fix, switch it off in `acevoperf.toml`. Then the recorder runs on both sides.
- **Keep the machine the same.** A graphics card that got hot or runs at another clock changes more than most fixes do.
- **Look at the middle frame and the slowest hundredth.** An average hides stutter.
- **Do it more than once.** A single drive can be luck.
