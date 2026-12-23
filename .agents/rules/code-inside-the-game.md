---
name: code-inside-the-game
kind: rule
description: how Rust code that runs inside the game's process is written, on top of Agent Setup's Rust rule
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
---

# Code inside the game

The mod runs inside the game's process, so these rules add to Agent Setup's Rust rule and win where the two differ.

- **Loading:** `DllMain` does nothing the loader does not need. Setup runs on the first call the game makes into the mod.
- **Entry points:** every function the game calls, an export, a COM method or a hook, runs its body under `catch_unwind` and falls back to the game's own call on a panic. It answers at once, never blocks, never waits on a lock the game may hold and does bounded work. This replaces the Rust rule's line on callbacks handing their data to a channel, since the game needs its answer now.
- **Threads:** an object the game calls from its own threads is `Send` and `Sync` and says why beside its type, which replaces the Rust rule's one owner thread line for it. The mod's own threads are plain `std` threads with an owner and a shutdown, and there is no async runtime.
- **Unsafe:** only `acevo-sys`, the raw bindings and game offsets, and `acevo-hook`, the safe wrappers over them, hold unsafe code. The one exception is the entry crate's exports, whose `#[unsafe(no_mangle)]` and calls hand the game's pointers to `acevo-hook` and do nothing else unsafe. Every other crate keeps the workspace's deny.
- **Game builds:** every patch, hook and offset, renderer patches included, names the game build it was read from. It checks the exe's build stamp and the exact bytes it replaces before it writes, and stands down with one log line on any mismatch.
- **Faults:** never probe memory by faulting. The game's crash logger stalls the faulting thread 120 to 210 ms on every first chance exception, even a handled one. Check a pointer by its structure, and use a structured exception handler only as a last resort.
- **Crates:** a feature is one crate that depends only on `acevo-core` and `acevo-hook`, never on another feature, so deleting its folder and one line in the entry crate removes it. An add-on that changes NVIDIA's runtimes is its own DLL with its own zip. The crate direction test in `acevo-core` holds the dependency direction.
- **Diagnostics:** every probe, trace and sampler lives in `acevo-diag`, behind the entry crate's `diag` feature, which player builds leave off. What drives the game for a test, such as playing a drive back, lives in `acevo-testbench` behind the same feature. Working crates report events through `acevo-core` and never import either.
- **Shipping:** a feature ships once the owner's launch shows the problem on the current game build and the mod's log shows the fix working. A setting a player can change in the game's menu is never shipped as a fix.
- **The rewrite:** nothing carries over from the C++ mod's code, so the Rust rule's line that a port keeps the old behaviour first does not apply.
