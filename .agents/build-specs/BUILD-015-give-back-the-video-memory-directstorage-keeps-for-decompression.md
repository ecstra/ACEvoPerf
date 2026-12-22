---
name: BUILD-015-give-back-the-video-memory-directstorage-keeps-for-decompression
kind: build-spec
description: about 260 MB of video memory DirectStorage holds for decompressing on the GPU, which the game never does, goes to its textures and meshes instead
updated: 2026-12-22
links: [docs/research/where-the-video-memory-goes-2026-12-22.md, docs/systems/directstorage-and-video-memory.md, build-specs/BUILD-014-keep-the-texture-pool-through-a-graphics-change.md, plans/rust-rewrite-for-0-10.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/give-back-the-decompression-memory
born: 2026-12-22
done: 2026-12-22
---

## Goal

DirectStorage keeps about 260 MB of video memory ready for decompressing files on the GPU. The game stores its files plain and never asks for it. On a 6 GB card that is a fifth of what the textures get. After this the memory is free, and the game's own sizing shares it between textures and meshes.

## Behaviour

- Before the game first asks DirectStorage for its factory, the mod tells DirectStorage to leave decompression on the GPU off, through its own documented setting `DisableGpuDecompression`.
- It does so on the game builds the mod knows, 0.10.1 and 0.10.2, whose files were checked to be plain.
- One log line says it was done, or why not.

## Edge cases

- A game build the mod does not know. The setting is left alone, since a later build may compress its files.
- DirectStorage refuses the setting. The game goes on as it is, with one warning that names the answer.
- The exe's stamp cannot be read. The setting is left alone, with one line.

## Out of scope

- Any other memory from the list in `docs/research/where-the-video-memory-goes-2026-12-22.md`.

## Decisions

- Is this the best method? The cause is a default of DirectStorage 1.2.3, which sets memory aside for every queue whether or not a request is compressed. The setting turns that default off at its source.
- A newer DirectStorage whose queues are made without decompression is out. It kept 11.5 MB against 1 MB in the tests of 2026-12-22 and would mean shipping another runtime.
- A smaller staging buffer is out, since a request larger than it fails and the memory for decompression would still be kept for the rest.
- The weakest point is a game update that starts to compress its files. They would then be decompressed on the CPU, which loads slower and breaks nothing. Keeping the setting to known builds means each new build is checked first.
- It was checked in the game on 2026-12-13, where the game's other objects fell from 380 to 120 MB at the menu, free roam streamed its track in 14.21 s, no slower than before, and the frame rate held. The game never set DirectStorage's configuration itself in any logged session, so nothing overwrites it.

## Proof

- `brain gates` green, with a test for which builds take the setting.
- The owner's drive, shared with BUILD-014. The log shows the setting taken, the game's own report shows about 260 MB less in other objects at the menu than the 380 MB of the drives before, and loads are no slower.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The tests | | agent | done |
| 2 | The feature crate and its log line | | agent | done |
| 3 | The docs | | agent | done |
| 4 | The gates green | | agent | done |
| 5 | The owner's drive | | agent | done |

