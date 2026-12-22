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

The cause, read from the 0.10.2 exe and checked against the drive of 2026-12-17.

- The sizing at RVA `0x1EF3710` sets the mesh budget and the texture pool, each to 0.4 of a remainder. The remainder comes from `0x1EAA5B0`, the budget the game saw first, less 800 MB, less what is in use beyond its textures and meshes.
- The game keeps a tally of its memory by kind, and it does add back what the textures and meshes hold.
- A graphics change makes a whole new renderer at RVA `0x8FC2D0`. The game waits for the GPU, empties its queue of memory to free at `0x1F23F70`, destroys the old renderer, builds the new one and sizes the pools at the end of that. The old renderer's memory goes into the queue after it was emptied, so it is still there when the sizing counts. The game's own shutdown at `0x8F93C0` empties the queue after each part it destroys, and this path does not.
- On 2026-12-17 use went from 4,443 to 5,067 MB at the first change and settled within two seconds, and later changes went from 3,868 to 4,607 MB and back. The first one ran past the budget of 5,013 MB for that second.
- For the first change the sum fits to the megabyte. 5,226 less 800 less the 1,407 MB of the log leaves 3,019 MB counted as other use, where the settled figure is about 2,395.
- Even the settled figure would give only 812 MB, against 1,136 at startup. The 800 MB are a reserve for the world, set aside at startup when nothing is loaded. In free roam the world already held about 809 MB of the use counted, and the 800 still came off, so the world is paid for twice. Without that the sum gives 1,132 MB, the startup size.
- Nothing sizes the pools again until the next change. After the first one the game used 3,872 of 5,226 MB, 74 percent.

## Winning it back

From a search on 2026-12-22 with small test programs on the reference machine, outside the game. Measured means those programs, and no launch of the game has tried any of it.

| What | Saves | How | Risk |
|---|---|---|---|
| DirectStorage's memory for GPU decompression | 260 MB, measured, and seen in the game on 2026-12-13 | `DisableGpuDecompression` before the game's first factory call, through our own proxy | Slower loads if Kunos starts to compress its files |
| Small mesh buffers made on their own instead of in the pool | About 370 MB in free roam and 227 at the Nürburgring, computed from the captured sizes | The game's allocator would do it by itself for buffers up to 32 KB, but the mesh pool is chosen first, at RVA `0x2078EA4` | Each takes longer to make, 854 against 32 ms for 4,306 of them, which may hitch the streaming. No gain under Proton |
| The two lists of visible objects | About 128 MB | A reserved buffer of the same size with only 32 MB behind it. A test of 96 MB with 24 behind it cost 24 | Objects past the mapped part vanish, so the highest use has to be logged on every track first |
| Direct3D's tight alignment | About 90 MB beyond the mesh step | A flag per buffer and a newer Direct3D runtime, which the game does not ship | Not every card and driver has it |
| Only the needed tiles of the terrain heights | Up to about 190 MB | Dropping and loading single tiles ourselves | The highest, since a wrong guess tears holes in the ground |

- The likely cause of the 8.5 ms is Windows moving a mesh heap out of video memory, since shared memory rose by about the size of one. The mesh heaps carry no higher priority than textures. This is a guess to test.
- A texture pool made of several heaps of 64 MB could grow without loading everything again. In another game seven heaps ran where one of 3.2 GB landed in system memory, by its author's own numbers.
- Titanfall 2 ranks each texture level by the pixels it covers for its size, and loads one only if it beats what it drops. That suits the ground and the other cars.
- A mod for Control fixed the same kind of shrinking pool with a fixed floor, and an automatic floor was no sharper there.

The sources of this part.

- Tight alignment: https://microsoft.github.io/DirectX-Specs/d3d/D3D12TightPlacedResourceAlignment.html
- Budgets and what Windows moves out: https://hvonck.com/blog/series/from-committed-to-demoted/fctd-12-advanced-budgets-and-demotion/
- Heaps of 64 MB in Snowdrop: https://media.gdcvault.com/gdc2024/Slides/GDC+slide+presentations/Viau_Gauthier_DX12+Memory+Management.pdf
- Titanfall 2's streaming: https://www.gdcvault.com/play/1024418/Efficient-Texture-Streaming-in-Titanfall
- The Control mod: https://github.com/Gabarsolon/texture-streaming-fixes

## Why 90 percent is about the limit

The game fills about 85 to 90 percent of its budget in free roam. On 2026-12-13 a larger pool took it to 93 to 95 percent and cost 8.5 ms a frame. So the way to sharper textures on 6 GB is wasting less inside the same 90 percent, and not filling the last tenth.

No fixed limit of 90 percent was found in the game's code. Two margins add up to one.

- Windows gives the game about 5.0 to 5.2 GB of the 6 GB card as its budget.
- The game's sizing gives 0.4 of the remainder to the textures and 0.4 to the meshes, so a fifth of it stays unused, about 630 MB of 3,156 in the session of 2026-12-22. It works that out at startup and at each graphics change, and never in between, however much stays free.

## The way proposed for the memory step

Told to the owner on 2026-12-22 after he asked about the better allocator and the 90 percent. It is step 3 of the order in the plan `rust-rewrite-for-0-10`, and its build spec still has to answer whether each part is the best method.

1. **Waste less first:** the small mesh buffers packed together, about 370 MB in free roam, which goes to the textures without going nearer the limit. The hitches it may cause while driving are measured before it stays.
2. **A texture pool that can grow and shrink:** heaps of 64 MB in place of one block, more of them while memory is free and fewer before it runs short. It should also help the blur after 3 to 4 minutes of free roam, when the pool is full, with and without the mod.
3. **The meshes kept on the card:** a higher residency priority for the mesh heaps, if moving one of them out is what costs the 8.5 ms. That guess is tested first.
4. **The target:** about 90 percent of the budget, the exact number found by test, below the 93 percent where it slowed down.

Under Proton the budget is the whole card, so the pool needs a margin of its own there, and packing the small buffers gains nothing. Nothing built so far keeps the game inside the card's memory under Proton, and the larger pool after a graphics change may make it tighter. A Linux player has to test it before anything is promised.
