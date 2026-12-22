---
name: where-the-video-memory-goes-2026-12-22
kind: doc
description: what fills the video memory in one free roam frame and one Nürburgring frame, with about 460 MB of free roam's lost to small mesh buffers rounded up to 64 KB, and the texture pool caught at half its size after a graphics change
updated: 2026-12-22
links: [docs/research/video-memory-practices-for-4-to-6-gb-cards.md, docs/research/free-roam-frame-capture-2026-12-22.md, docs/systems/directstorage-and-video-memory.md, bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md]
author: ecstra
editor: ecstra
---

# Where the video memory goes 2026-12-22

Read from the heaps and resources PIX saved with the two captures of 2026-12-22, in `logs/pix-1-20261222/`, on the 6 GB reference machine with a budget of about 5 GB. Free roam was captured before any graphics change and the Nürburgring after two of them.

The capture leaves out what the game does not own, such as DirectStorage's and DLSS's memory. So the parts below add up to less than the 4.2 to 4.4 GB the game reports in free roam.

## The parts

| Part | Free roam | Nürburgring, after the graphics changes |
|---|---|---|
| Texture pool, one heap | 1,158 MB | 562 MB |
| Mesh heaps of 32 MB each | 1,120 MB | 544 MB |
| Targets and textures of the renderer | 801 MB | not added up |
| Buffers of the renderer on their own | 309 MB | not added up |
| The heap behind the instance buffer | 256 MB, 171 of it mapped | 256 MB, 150 of it mapped |
| Other heaps | 312 MB | 568 MB |

## What is wasted

- **Small mesh buffers:** each mesh buffer gets blocks of 64 KB of its own. In free roam 10,118 buffers hold 622 MB and take 1,082 MB, so 460 MB is lost to rounding. 4,306 of them are smaller than 16 KB. The Nürburgring loses 285 of 535 MB. The heaps are otherwise full, with 37 MB of holes in free roam.
- **The lists of visible objects:** the culling pass keeps two buffers of 96 MB, one of which this frame did not touch. No object of the frame could write past 17 MB of either.
- **Ground heights:** the terrain's height and material textures are not compressed, 4 bytes a texel. Two of them were mapped with 98 MB each, their whole finest level, and the other 98 with about 1 to 2 MB. The ground is drawn at that detail only near the camera. A corner where four squares meet could ask for four of them, a third of the pool, which is a guess to check against the blur.
- **DirectStorage:** about 260 MB for GPU decompression the game does not use, as BUG-002 measured on 2026-12-13.

Together that is up to about 1 GB. How much of it a mod can win back is open.

The mapped sizes of textures may count tiles a texture gave up earlier, since the streamer does not unmap them. Free roam's add up to 1,288 MB in a pool of 1,158 MB.

## The pool that shrinks

The Nürburgring frame shows it caught in the act. The texture pool stood at 562 MB with 509 MB of tiles mapped, while the game's own heaps held about 900 MB less than in free roam. So the textures were starved with memory to spare.

## Why 90 percent is about the limit

The game fills about 85 to 90 percent of its budget in free roam. On 2026-12-13 a larger pool took it to 93 to 95 percent and cost 8.5 ms a frame. So the way to sharper textures on 6 GB is wasting less inside the same 90 percent, and not filling the last tenth.
