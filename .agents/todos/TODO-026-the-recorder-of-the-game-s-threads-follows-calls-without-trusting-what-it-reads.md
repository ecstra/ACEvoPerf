---
name: TODO-026-the-recorder-of-the-game-s-threads-follows-calls-without-trusting-what-it-reads
kind: todo
description: the development build's look at the game's threads ended the game once and is off unless asked for, until it walks a stack by reads that cannot fault
updated: 2026-12-25
links: [build-specs/BUILD-037-test-builds-write-down-what-the-game-does-in-a-long-frame.md, docs/ops/measuring.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: tooling
born: 2026-12-25
---

## What

On 2026-12-25 at 16:22:34 the game ended as the owner paused, `logs/parts-1-20261225`, development build 5c8a9e2. The thread that ended it was the mod's own, `acevo-diag stalls`, in `RtlVirtualUnwind`, reading `0xB700000005`. The dump has the code, `RtlpUnwindPrologue+0x11A`, `mov rcx,[r8]`.

Windows works out a frame's caller from the registers and the stack it is handed, and reads wherever they point. For a thread caught in code that Windows has no table for, such as the menus' script engine, the walk goes on with a guess, and one wrong guess names an address where nothing is. The mod hands it a copy of the stack, which makes the reads harmless only where the frame's own numbers are right.

So the thread that looks is off in every launch but one that has a file `acevo_look_at_threads.txt` in the development build's home folder.

## Done when

- The walk is the mod's own. It reads the tables with `read_memory` and the stack from the copy alone, each address checked, and ends where one is outside.
- A test walks made up tables and stacks, a frame register that points nowhere among them, and the frames of a thread of its own agree with what Windows says of them.
- A launch with it on goes through the menus, a drive and three pauses.
