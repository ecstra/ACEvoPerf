---
name: BUILD-005-cancel-a-tile-wait-once-the-game-has-stopped
kind: build-spec
description: a texture load stuck waiting on the full tile pool is cancelled through the game's own cancel path once frames have stopped for 10 s and the window reads as hung, ending the hang after free roam
updated: 2026-12-13
links: [bugs/BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/hang-after-free-roam
born: 2026-12-13
done: 2026-12-13
---

## Goal

The game never hangs when leaving free roam or quitting (BUG-001). A texture load waiting on the full tile pool is cancelled through the game's own cancel path, once the game thread has stopped for good, so the teardown carries on.

## Behaviour

- At setup, on exe stamp `0x6B1BDFE2` only, the mod checks the 13 bytes at RVA `0x1E82BC5` (`48 8B 45 58 48 8B 48 08 E8 64 D7 2F FE`, the slot loop's call to its fiber yield through the thunk at RVA `0x180336`) and the loop's flag check at RVA `0x1E82B50` (`0F B6 0F 90 84 C9 0F 85`). Where both match, it points that one call at a stub of its own placed within 2 GB of the exe. On any mismatch it logs one line and patches nothing.
- The stub hands the mod the loop's cancel flag (`rdi`) and the streaming object (`r14`), then goes on into the game's own yield unchanged. It carries unwind data, so a stack walk passes through it. The check also covers the loop's read of the pool through `r14` at RVA `0x1E82B66`.
- The mod sets the cancel flag only when both hold: the frame counter the object points at from `+0xC0D6A8` has not moved for 10 s of slot waiting, and Windows reads the game's window as hung, so the game thread has stopped pumping messages. Otherwise it does nothing and the game waits as before.
- Once frames are seen stopped that way, every further slot wait in the same stop is cancelled at once, so a teardown that makes many textures does not wait 10 s for each. A moving frame counter ends the stop.
- The loop then sees the flag, returns its slots to the pool and returns nothing. Its caller sees the flag, puts the texture's requested tier back to its resident one and returns. The task finishes, the game thread's wait ends and the teardown carries on.
- One log line per stop says how long frames had stopped and how many loads were cancelled.
- The setting that changes the 10 s and the hung window check exists only in a development build, for the safety launch below.
- Every pass through the wait adds to a count in `acevo-core`, which a development build's memory sampler logs every 10 s, so the log shows how often the tile pool runs full while driving (BUG-002) and that the stub is reached.

## Edge cases

- Normal loads stop frames for up to 7.2 s on the reference machine, measured with PresentMon on 2026-12-13, and longer on slower PCs. The 10 s and the hung window check keep a long load from counting, and where a load does run past both, the cost is one texture load cancelled while nothing renders.
- Switching to another window keeps the game pumping messages, so its window never reads as hung and nothing is cancelled.
- The frame counter and the flag are read and written through the process's memory functions, never by a pointer the mod could fault on, and a read that fails cancels nothing.
- A panic in the mod's side never reaches the game. The game's yield runs as it would have.
- The patch stays for the life of the process. Nothing is removed at exit.
- A texture created during a load with its first tier cancelled starts with no tier resident. The safety launch checks that the streamer fills it in.

## Out of scope

- Sizing the tile pool from the budget (BUG-002).
- Retiring freed slots by GPU fence, which would also end the wait but races the game thread's own recycling.

## Decisions

- Offsets, expected bytes and the Win32 bindings for memory protection and windows live in `acevo-sys`. The code cave, the call redirect with its byte check, the stub and the reads and writes of the game's memory live in `acevo-hook`. The rule that decides when to cancel is a plain function in a new feature crate, `acevo-tile-wait`, depending only on `acevo-core` and `acevo-hook`, wired in the entry crate's setup for player builds too.
- The `windows-sys` features `Win32_System_Memory` and `Win32_UI_WindowsAndMessaging` are added, and no new outside crate.
- DEC-002, the entry point stays `dstorage.dll`.

## Proof

- `brain gates` green.
- Unit tests for the rule (no cancel before 10 s, none while the window answers, none while frames move, cancel at once after the first in a stop, a moving counter ending the stop), the stub's bytes for given addresses, and the byte check standing down on any mismatch.
- A safety launch with a development build set to 0.5 s and no hung window check, so loads cancel some first tiers. The owner looks for black or missing textures after a Nürburgring load, a free roam load and a return to the menu.
- Tests that run the real stub on the processor, through the cave, the unwind registration and a retargeted call, with the game's registers set as its loop sets them, and read a frame counter and write a flag laid out as the game's are, through the process's memory functions.
- A fix launch with the player settings. The owner drives free roam and quits to the menu and to the desktop until four exits pass, where three of six hung before, and the log names any stop it ended.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Tests for the rule, the stub and the byte check, failing first | | agent | done |
| 2 | The offsets and bindings in acevo-sys | | agent | done |
| 3 | The code cave, the redirect, the stub and the memory reads and writes in acevo-hook | | agent | done |
| 4 | The rule and its wiring in acevo-tile-wait and the entry crate | | agent | done |
| 5 | The gates green | | agent | done |
| 6 | The owner's safety launch | | agent | done |
| 7 | The owner's fix launch | | agent | done |

