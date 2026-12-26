---
name: directstorage-and-video-memory
kind: doc
description: the queues, the staging buffer, tiled textures and how the engine sizes the tile pool and mesh budget from what is left, with what 0.10.1 logs
updated: 2026-12-24
links: []
author: ecstra
editor: ecstra
---

# DirectStorage and video memory

Most of this was learned on 0.9.0 and 0.9.1, so each fact needs rechecking on 0.10 unless it sits
under the 0.10.1 heading at the end.

## Queues

- Three queues, all at capacity 8192 (the maximum), priority normal, no compression on any request.
  - `FileToMemory Queue`: package to CPU memory, XOR decoded on the CPU after, one whole package
    entry per request. The largest are audio banks of up to about 96 MB.
  - `GpuUpload Memory Queue`: CPU memory to buffers and texture regions, one subresource per request.
  - `GpuUpload File Queue`: package straight into reserved texture tiles.
- The package's table of contents never goes through DirectStorage. The engine reads it with plain
  file reads at startup.

## The staging buffer

- 0.9.x called `SetStagingBufferSize(1024 MB)` once after creating the factory and never called
  `DStorageSetConfiguration`. The runtime kept two buffers of that size in video memory and two on
  the CPU side, per factory and device. On a 6 GB card those 2 GB starved the pools.
- The old mod capped it at 128 MB, which fixed vanishing menu icons and crashes at startup and on
  car or track change. A request larger than the staging buffer fails, so a cap must stay above the
  largest request.

## Tiled textures

- Textures are cooked as 64 KB tiled resources (`TextureMetadata.TilingInfo`) in BC formats and
  stored plain in the package, so DirectStorage writes tiles straight into the pool.
- The tile pool is one fixed heap, 16,384 tiles at 1024 MB. The tile queue carries whole standard
  mips and the file to memory queue carries the packed tail.
- A dropped mip's tiles go back to a first in first out free list two frames later with no unmap, so
  a reload always lands on new slots.
- Nothing in the game writes into a streamed texture at run time, only DirectStorage does.

## How the pools are sized

- After its own allocations the engine (`DeviceAllocator.cpp`) takes what is left of the video memory
  budget, the remainder, and sets the texture pool to 0.4 of it and the mesh budget to
  `max(256, 0.4 x remainder)` with no ceiling.
- Sizing runs when video settings are applied. On 0.9.0 that happened at the menu, the race load and
  a restart while the old scene was still resident, so the pool shrank from 1117 to 633 and 526 MB.
  On 0.9.1 it ran once per launch.
- `force_canonical_pool_sizes` swaps the formula for the `texturePoolSize` define, 1433, 2048, 3072 or
  6144 MB for Low to Ultra, and unset means Low. `tile_pool_mb` fixes the tile pool whatever that
  flag says, so with both set the canonical flag only sets the mesh budget.
- On a 6 GB card the game's 1024 MB staging buffers left both pools near 400 MB, the blurry texture
  bug. With 128 MB they came out near 1115 MB.

Read on 2026-12-24 from the 0.10.2 exe, whose remainder is the budget less 800 MB less what is in use beyond the pools, as `docs/research/where-the-video-memory-goes-2026-12-22.md` has it.

- **The texture pool grows with the card**, read on 2026-12-26 after the owner asked how a 5080 does it. The sizing at `0x1EA1D70` takes 0.4 of the remainder, at least 512 MB and at most the number at `+0xD3CC` of the streaming object. That number comes from `texturePoolSize`, 1433, 2048, 3072 or 6144. As the window is made, `0x1F15805`, the game sets it by the budget Windows gives it, whatever the settings file says.

| Budget | `texturePoolSize` | At most |
|---|---|---|
| up to 9,000 MB | Low | 1,433 MB |
| above 9,000 | Medium | 2,048 MB |
| above 12,000 | High | 3,072 MB |
| above 20,000 | Ultra | 6,144 MB |

- So a card with 16 GB gets up to 3,072 MB and one with 24 GB 6,144. Until that day this page said that every card stops at 1,433 MB, which was read from the sizing alone and was wrong.
- The menu has a slider for it that its style sheet hides, `.texturepool`. Its presets move it all the same, to Low for the lowest, Medium for the next three and High for Ultra, `components.js` in the package. What the game does with that while it runs was not tried.
- The game has a switch of its own for the budget it is told, `vram_budget_mb`, at `0x722B3B4` and read at `0x2082970`, and `potato`, which tells it 6,144 MB.
- The mesh budget is 0.4 of the same remainder, at least 256 MB, `0x1EA1B80`, with no upper limit. The game asks for the two one after the other, at the sizing `0x1EF3710`, each through a call of its own, so they can be given different answers.
- The pool is one heap, made at `0x1EB02F0`, with a list of its free tiles beside it. The game can remake it at another size while it runs, `0x1EB0560`. That waits for every load, lets go of every texture, waits for the card, makes the new heap, frees the old one and loads the textures again, so it suits a loading screen and not a drive. On 2026-12-24 it took 7 s in free roam and 10 more until the pool was full again.
- Of a texture whose byte at `+0x178` is set only the coarsest level comes back then, which is all but 64 of them in the snapshot of 2026-12-22, and the streamer or the ground asks for the rest. The others, mostly pictures of the menu, come back as they were. Together that was 400 MB.
- No other code maps a whole texture to nothing, `0x1EB1100`, so only a new pool takes away what the mod mapped.
- The heap is used at two places alone, where tiles are mapped to a texture, `0x1EB1326` and `0x21AECDD`.

## The mesh streamer

- No hysteresis. A mesh with no demand last frame drops to its coarsest tier at once.
- The drawn level is the coarser of the distance level and the finest loaded tier, so a bigger budget
  never draws finer than the distance rule asks. The cost of a 1433 MB budget on 0.9.1 was authored
  LOD0 and LOD1 detail being drawn, not an engine fault.
- `-log_info=meshStreamer` on the command line makes it log `tracked N, used N MB, budget N MB`.

Read on 2026-12-24 from the 0.10.2 exe, the pass at `0x2183300`. Its places are in `layout` of `crates/acevo-sys/src/game.rs`.

- It runs on every fourth call. Each model wants the step of the finest model level the main view drew of it in the last frame, `0x2133D70`. One the main view did not draw wants its coarsest, so a road out of view goes down.
- A step that is no longer wanted is dropped after 2 s, the 2,000 at `+0xA0`. Loads go by distance, the nearest first, and one that does not fit the budget at `+0x98` gets a coarser step instead. What it already holds goes up to the whole budget, and a finer step only up to nine tenths of it, the 10 at `+0xA4`. The room counts as the memory really takes, with the rounding of small buffers in it.
- The distance comes from the function that draws the model. For a model drawn many times at once, `0x1FFFBD0`, it is the nearest point of its placed boxes. For one placed on its own, `0x1FFF8E0`, it is the middle of the box as it lies in the model's file, so such a model counts as far away as the camera is from the world's origin, 5 to 7 km on the Eifel map. The road pieces are drawn that way and come last, BUG-004.
- An entry's mark at `+0x18` keeps a model out of the budget and sorts it first. The game sets it from bit 6 of the draw's flags, and such a model also gets its finest step at any distance.
- A model's kind is at `+0x30`, as in its file, and 6 is a road piece. Its box in the file is at `+0x60` and that box's middle at `+0x78`.
- The road models of free roam lie in `content\tracks\eifel\generated\roadmeshes`, up to three steps each in the snapshot of 2026-12-22.

### The buffers of a model

Read on 2026-12-24 from the 0.10.2 exe. The places are in `ModelPieces` of the same file.

- One function builds a level of a model, `0x20E26F0`. It makes a buffer for the vertices, one for the outline shadows are drawn with and one for the indices, and up to four more where the card bends the model. Data at hand goes through `0x1E94620` for vertices and `0x1E922C0` for indices.
- Each buffer is an object of 0x38 bytes, made at `0x2078C00`, around a resource of its own in the game's pool for models. That pool gives out whole slots of 64 KB. The object has the resource at `+0x10` and the bytes the game counts for it at `+0x28`.
- Drawing takes a buffer's address once, as it is made, through `0x207FA20`. The data comes with a DirectStorage request, whose place in the buffer is the load's own at `+0x80`, always 0 in the game, `0x21AF3AC` and `0x21AF8FB`. A few are filled through a list of commands the maker is handed.
- A model that bends has its meshes made by the same function with the mark that the card may write to them. In the two frames captured on 2026-12-22 nothing did. Beside them each such model on the map keeps two skeletons of 16,384 bytes, room for 256 bones, made at `0x20EC9F0` the first time it is drawn. They are filled by a copy on the first queue, `0x1EABEF0`, 64 to 8,512 bytes in the captured frame, and read through a view that starts at the buffer's first byte. Everything of a frame runs on one queue. The second direct queue only gets the changes of state around DirectStorage's loads, which leave out what is loaded in the common state, as a skeleton is.
- Since BUILD-031 both share. The meshes go through the places above and lie in blocks with the mark. For the skeletons `model_pieces` in `acevo-hook` adds the place in the three functions they go through, the view for reading `0x207A360`, the one for writing `0x207B3A0` and the copy `0x2078260`.
- A deleted level's objects go into one of three lists, by the frame's number, `0x1EAF5B0`, and are freed at `0x206D000` once their list comes round, three frames later. The game's allocator may give the memory out again at once.
- **Old textures go through the same lists.** `0x1EA3B90` empties the one whose turn it is as a frame starts, called at `0x1EA1296`, and all three before a graphics change, called at `0x1EA404C`. It gives back every texture and buffer in there at once. While driving that came once a second and held the frame for up to 46 ms, BUG-034. In 172 of 201 looks Windows' kernel was freeing addresses on the card for the driver, and in none was it freeing memory, which fits tiled textures.
- What the mod does about it since BUILD-039. `acevo-old-memory`, through `old_memory` in `acevo-hook`, stands at both calls and at the giving back in between, `0x1EA3D8E` and `0x1EA3D9B`. What a frame's list holds goes into a line of the mod's. Each frame gives back the oldest for 1 ms, at least a thirtieth of the line, and all beyond 128 MB. Before a graphics change the whole line goes first. The second list in there, `0x206D100`, stays the game's.
- Nothing else in the exe takes the resource out of these objects. That was looked for from the four fields of a level that hold them, `+0xD0` to `+0xE8`, through every function between `0x900000` and `0x2260000`.
- What the mod does about it since BUILD-027. `acevo-model-pieces` hands out places in shared blocks of 4 MB, and `model_pieces` in `acevo-hook` answers for a piece in those functions. A piece's object has the block's resource, no allocation and nothing counted. The top bit of its word at `+0x18`, where an upload buffer has the address a program writes at, marks it, with its address on the card below the bit, and its place is in the unused last four bytes.

## Seen on 0.10.1

- With no mod the game logs `[DirectStorage] staging buffer 128 MB`, the same cap the old mod applied.
- Video memory budget 5226 MB on the 6 GB card. At startup `[Tile Pool] sized to 1024 MB`, then
  `[Mesh Streamer] remainder 2897 MB -> mesh budget 1158 MB` and
  `[Tile Pool] remainder 2897 MB -> texture pool 1158 MB (was 1024)`, the same 0.4 factor.
- On 2026-12-12 a later sizing in the same session logged `remainder 2007 MB -> mesh budget 802 MB`.
  The exe runs the sizing at startup and after a video settings change, never at a load, and applies
  a new texture pool only 100 MB or more from the current one (BUG-002).
- DirectStorage holds about 260 MB of video memory for GPU decompression, which the game never uses,
  since its streamed `.texturemips` files are stored plain. With it disabled through the proxy on
  2026-12-13 the game's other objects fell from 380 to 120 MB at the menu, loads ran no slower, and the
  game's own sizing gave textures and meshes 1222 MB each with free roam's frame rate unchanged.
- Applying video settings mid session sizes again from what is free right then, and the pools never
  grow back that session. Turning DLSS on after a start without it gave a 1120 MB remainder, a 448 MB
  mesh budget and a 512 MB texture pool, and the free roam load after it hung.
- With the old mod's flags applied, `force_canonical_pool_sizes` forced a 1433 MB mesh budget.
- The patch notes claim a staging buffer that follows the DirectStorage spec and chunks large files,
  new pool sizing with a safe margin on lower end cards, a residency policy that holds back
  allocations while loading, and big RAM and VRAM savings.

## How 0.10.2 sizes the pools

Read from the 0.10.2 exe on 2026-12-22, RVAs from its base.

- The renderer is made at `0x8FC2D0`, at startup and again on every graphics change. The function
  empties the queue of memory to free (`0x1F23F70`), destroys the old renderer where there is one
  (`0x1F87EE0`) and builds the new one (`0x1F7E7E0`), whose last step is the sizing (`0x1EF3710`).
- The sizing asks `0x1EAA5B0` for the remainder, once for the meshes and once for the textures. That is
  the first budget the game read, less 800 MB for the world, less what is in use beyond its own
  meshes and texture tiles, and never less than 0. It answers -1 where the budget could not be asked.
- The game keeps a tally of its memory by kind, 8 bytes each from `+0x468` of its device object, which
  its log prints as `Memory Bucket Usages`. Kind 3 is meshes, 4 texture tiles, and `0x1A`, `0x1B` and
  `0x2F` the debug, car and skeleton meshes. The remainder gives those five back.
- The mesh budget is 0.4 of the remainder and at least 256 MB, the texture pool 0.4 of it between 512 MB
  and the pool's cap, and a pool within 100 MB of the one in place is left alone.
- `acevo-decompression` turns off DirectStorage's memory for decompressing on the GPU before the first
  factory call, on 0.10.1 and 0.10.2 only. Of 0.10.2's 46,978 `.texturemips` files 500 were sampled
  on 2026-12-22 and none was compressed. A new game build is checked before it joins the list.
- `acevo-pool-sizing` corrects two mistakes in it at a graphics change (BUG-002). The old renderer
  is still in the queue while the game counts, and the 800 MB come off for a world already loaded.
  The mod answers the remainder of the startup sizing, less what the new renderer takes beyond the
  smallest so far and less what the world holds past the 800 MB. It frees nothing itself. Emptying the
  queue before the new renderer was built, as it first did, is the main suspect for a hang (BUG-006).
- What a renderer takes is the remainder before it is built less the one its pools are sized from. At
  startup about 300 MB more load beside the first one and stay, 956 MB against the 653 its freeing
  gave back on 2026-12-22.
- That number is short of what a renderer takes in the end, by 230 MB at supersampling of 200 percent. So
  60 frames after each new one the mod asks for the remainder again, through the end of a frame. The
  difference to the one before the change is what the new one takes beyond the old one (BUG-027).
- BUILD-028, set aside on 2026-12-24 and on a branch of its own, had the mod share the remainder out by
  itself. The game asks for models first and for textures second, so each can be answered with two and
  a half times its size. The limit at `+0xD3CC` is loaded after the second ask, and the budget the game
  goes by is the first one it was told, at `+0xD3D0`.
- A graphics change takes about 716 MB more for under half a second on the reference machine, while
  the old renderer waits to be freed. The texture pool stays the same one through it, since its new
  size is within 100 MB of the old.
- **So the fifth of the remainder the game leaves free has a use**, it holds that second renderer. With
  less free the change goes past the budget for a moment, and the frame rate can stay low until the
  game is quit, seen twice on 2026-12-24 with pools of 1,699 and 1,704 MB. Whatever is made past the
  budget may lie off the card, where it reads at 6 GB a second in place of 118.
- Where a new pool has to come, `pool_remake` in `acevo-hook` stands at the call `0x1EB0880`. It evicts
  the old heap first, the object at `+0xD3B8` with the heap at its `+0x08`, and the game frees it as
  before once the new one is made. It also counts the new pools, which is how the ground of
  `ground-detail` knows that its blocks are gone (BUG-026).
- What the mesh budget is held against is the sum of four counters in the renderer's memory, at
  `+0x480`, `+0x538`, `+0x540` and `+0x5E0`, read by `0x1EAA960`.

Sources are the C++ mod's brain, `docs/systems/directstorage-streaming.md`,
`docs/research/mesh-level-of-detail-2026-09-14.md` and `memory/game-requests-1gb-staging-buffer.md`.

