# Building and testing

## Build the mod

You need Windows, [Rust](https://rustup.rs) and the Visual Studio C++ build tools. `rust-toolchain.toml` selects the right compiler version, and rustup downloads it on the first build.

```bash
cargo xtask zip
```

The unpacked files are in `target/xtask/player`. Close the game before you copy them into its folder.

## Checks

Run these before you open a pull request.

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo deny --locked check
```

Install the last one with `cargo install --locked cargo-deny`.

I also run [cargo-gamma](https://crates.io/crates/cargo-gamma), a mutation testing tool, on every change. You don't have to, but it shows you what I'll see. Run `git add` on new files first, because `git diff` leaves out untracked ones.

```bash
git diff --merge-base 0.5 | cargo gamma run --workspace --in-diff -
```

If no test can catch a mutation, add `// #[gamma::skip(reason = "...")]` above the code. Files that only call Windows or the game are excluded in `gamma.toml`.

Tests that need the game's files or a graphics card are marked `#[ignore]`, with a note on what they need.

## Test builds

```bash
cargo xtask test-build
```

A test build records performance data and adds the shortcuts below. The files are in `target/xtask/test-build`. Copy them into the game's folder like a normal build.

| Shortcut | Action |
|---|---|
| Ctrl+Shift+F6 | Turns the fix under test off and on every four seconds while you drive. In a replay, takes screenshots with and without it |
| Ctrl+Shift+F7 | Plays the open replay twice, once to measure performance and once to take screenshots |
| Ctrl+Shift+F8 | Jumps to 30 points in the open replay to test loading |
| Ctrl+Shift+F9 | Saves the current drive as a replay, also in free roam |

A sound plays when a test starts and when it ends. Press the same keys again to stop a test early. While you drive, F6 only stops that way.

Don't upload replay files. They contain the names and Steam IDs of the drivers.

To use F6 with your own fix, give its hook a `rest` function that disables it, like the one in `crates/features/rendering/src/async_submit/hook.rs`. Call it from `put_under_test` in `crates/lab/src/bench.rs`. If the fix is in `loading` or `textures`, add that group to the dependencies in `crates/lab/Cargo.toml` first.

You can test VR and triple screens without the hardware. Create `%LOCALAPPDATA%\ACEvoPerf\acevo_test.txt` and write one word in it.

| Word | Views |
|---|---|
| `stereo` | A headset with one view per eye |
| `quad` | A headset with two views per eye |
| `triple` | Triple screens |

The game then draws the views side by side on your monitor. Delete the file to go back to normal.

## Read a recording

Every launch of a test build creates a folder in `%LOCALAPPDATA%\ACEvoPerf\sessions`. Pass its path to `cargo tools`.

```bash
cargo tools drive SESSION
```

| Command | Output |
|---|---|
| `drive` | Frame rate, slow frames, memory use and GPU time per pass |
| `compare` | Differences between two drives on the same route |
| `turns` | Results of an F6 test |
| `replay` | Differences between two F7 runs. Pass the `replay-1` folder of each |
| `hitches` | Every long frame and which parts of it took longer than usual |
| `loads` | Startup and loading times |

Run `cargo tools help` for the other commands and their options.

## Compare performance

Measure with the same car, route, camera and graphics settings, and use the same test build for both runs. Turn your fix off in `acevoperf.toml` for the baseline. Race replays give the most reliable numbers, because free roam generates new traffic on every run.

Compare the median frame rate and the 1% low. Repeat the measurement at least once, and check that the GPU ran at the same clock speed each time.
