---
name: reading-the-game-s-code-and-memory
kind: doc
description: how the debugger and acevo-tools read a hung game, a dump and the exe, as the hang and the pool sizing were read
updated: 2026-12-17
links: [docs/ops/measuring.md, bugs/BUG-001-the-game-hangs-after-free-roam-with-its-resource-manager-spinning.md, bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md]
author: ecstra
editor: ecstra
---

How the game's code and memory are read when a bug needs it, as the hang after free roam and the pool sizing were read on 2026-12-13. The tools are Microsoft's `cdb` and this repository's `acevo-tools`. Nothing here writes into the game. The mod's own patches are the only writes, and they check the build and the bytes first.

## The debugger

- `cdb.exe` comes with the Windows SDK's Debugging Tools, in `<Windows Kits>\10\Debuggers\x64\`. It reads a dump or attaches to the running game.
- `-pv -p <pid>` attaches without becoming the game's debugger. It holds the threads only while its commands run, so a hung or running game can be read and left as it was. `qd` detaches.
- `-z <dump>` reads a dump, with `-i <game folder> -y <game folder>` so the exe's code and its unwind data load from the install.
- The exe carries no symbols. `cdb` names its code relative to the nearest export, `tm_sdk_installer_get_error_str` at RVA `0x1CA90E` on 0.10.1, so `E+0x28ac66c` in a stack is RVA `0x1CA90E + 0x28ac66c`. The exe also names every RVA by itself as `AssettoCorsaEVO+0x<rva>`.

## Reading a hung game

1. The game's newest log and the mod's files are copied into `logs/<session>/` first, as the measuring doc says, since the game's own log stops in its buffer at a hang.
2. A dump without stopping the game, `.dump /mhit <file>`, keeps every thread's stack and the memory they point at, about 1 MB.
3. Every thread's stack, `~*k 40`, shows which threads work and which wait. The game's threads carry names, `GameThread`, `Resource Manager Worker 0` and so on.
4. Several live snapshots a few seconds apart tell a stuck lock from a loop that keeps going. One snapshot of the first hang read as a lock left taken, and four snapshots of the second showed threads that kept moving.
5. `.fnent <address>` gives the function a return address sits in, from the exe's unwind data, and `uf <address>` disassembles all of it.
6. `.frame /c <n>` then `r` gives a frame's registers as unwinding restores them, so the object a loop works on can be read with `dq` and `db`.
7. `acevo-tools hang` runs these steps, and catches a resource manager worker inside the tile wait with the pool and the flag it reads.

## Reading the exe

`acevo-tools exe` answers from the exe file alone.

- `stamp` gives the build. Every offset the mod uses names the build it was read from.
- `strings <text>` finds a log line's format string and the code that loads it, which names a function by what it logs.
- `callers <rva>` finds the calls to a function, through the five byte jump thunks an incremental link puts in front of almost every call.
- `rtti <vtable rva>` names the class behind a vtable from the exe's RTTI. The vtables a function writes name the constructor or destructor it is.
- `refs <rva>` finds the code reading a global, such as a gflags setting's value.
- `flags [filter]` lists the gflags registrations with their source file, type, default and help.
- `flag <name>` gives where one flag keeps its value and its default, and the code pointing at each.
- `bytes <rva> <len>` shows the bytes a patch checks before it writes.

## What these found

- The hang after free roam, a wait between the game thread and a terrain task, in BUG-001.
- How the game sizes its pools, the 100 MB dead zone and the `tile_pool_mb` setting, in BUG-002.
- The offsets in `crates/acevo-sys/src/game.rs`, each with the bytes it was read from.

## Bringing the patches to a new build

0.10.2 was the first, on 2026-12-17, and took these steps.

1. `acevo-tools exe stamp` names the new build, and `exe strings +release.` gives its name, such as `0.10.2+release.122`.
2. Each patch spot is searched for in the new exe by the bytes it holds, with the four bytes of every call's target as wildcards, since those change whenever the code moves. A spot found once, at the same distances from its neighbours as on the last build, is the same code moved whole. On 0.10.2 the slot wait's flag check, pool read and yield sat 0x16 and 0x75 apart as on 0.10.1, and the pool sizing handoff kept every byte but its call target.
3. A thunk is read off its call, the call's address plus five plus its signed four byte offset, and `exe bytes <thunk> 5` shows the jump there.
4. A setting the mod writes, such as `tile_pool_mb`, comes from `exe flag <name>`, which names where it keeps its value.
5. The game's structure offsets hold where the new code reads them through the same instructions, such as `mov rcx,[rdi+0C0D6A8h]` for the frame counter's pointer.
6. The new build gets its own `Build` table in `crates/acevo-sys/src/game.rs` and its name in `KNOWN_BUILDS` in `crates/acevo-core/src/game_build.rs`. The tests hold the two lists to the same builds and every table's calls to its own thunks.
7. The owner's launch on the new build shows the patches installing in the log.

The search in step 2 was a one off script over the exe, and the port command TODO-005 names is to do it from each spot's anchors.
