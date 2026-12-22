---
name: free-roam-frame-capture-2026-12-22
kind: doc
description: what one free roam frame is made of from PIX, with hidden objects, needless terrain and unshared vertices holding about half of its geometry time, and what replaying the frame without them saves
updated: 2026-12-22
links: [docs/research/free-roam-gpu-steps-2026-12-17.md, docs/research/replacing-render-steps.md, docs/research/lighter-content-through-the-package.md]
author: ecstra
editor: ecstra
---

# Free roam frame capture 2026-12-22

Three PIX captures by the owner on 0.10.2+release.122, on the reference machine at 1080p with the owner's settings. One is free roam at the Eifel, parked at map position 3284, 4869 beside a farmhouse with the camera inside a bush, with DLSS at 1440x810. One is the same spot with upscaling off, and one is the Nürburgring. They live in `logs/pix-1-20261222/`, which git ignores, with the replay tools in its `replay` folder.

It is one parked view, so the shares below move with the place. A drive has to confirm them.

## How it was measured

- The game starts through `pixtool`, F11 takes a capture, and `pixtool save-event-list` with every counter lists each draw with its triangles, vertex runs, pixels and GPU time.
- `pixtool export-to-cpp --use-replay-time-executeindirect-buffers` writes the frame as a C++ program whose culling shaders still decide what is drawn. Built with timestamps around every command list, it replays the frame on the reference machine with one thing changed at a time and compares the depth image pixel by pixel.
- A shader of our own with the game's culling rule gave the same draws and triangles as the game's, so the rule is read right. A rule made wrong on purpose changed 16,390 depth pixels, so the comparison catches a mistake.
- The replay has no DLSS, which leaves its final image black but for the UI. The depth image and the scene's colours from just before DLSS both hold the whole view, so those two are compared. The colours drift by themselves from frame to frame, so each setting runs fresh from the capture and is held against a second run of the game's own settings.

## Geometry limits free roam, not pixels

- With 78 percent more pixels the depth pre-pass cost the same and the main pass 17 percent more.
- The main pass draws 6.9 million triangles with 14.7 million vertex runs to shade 1.18 million pixels. The depth pre-pass draws the same triangles before it.
- Of 1,776 main pass draws, 1,432 end up with no pixel at all.

## What the two geometry passes draw

Indirect draws only, each tied to its object through the culling pass's own tables. The player's car and a few other direct draws add about 1.8 ms.

| Kind | Triangles in one pass | ms in both passes | Pixels in the main pass |
|---|---|---|---|
| Forest trees, mostly far card models | 1,470,000 | 2.87 | 64,587 |
| Grass | 822,000 | 1.71 | 73,608 |
| Terrain | 1,696,000 | 1.11 | 141,021 |
| Parked cars | 951,000 | 1.09 | 48 |
| Bushes and other vegetation | 410,000 | 1.30 | 560,468 |
| Barriers, props, hedges, buildings, roads and the rest | 605,000 | 1.05 | 86,000 |

The trees are named by inference. They are the group the engine gives one fixed box, they stand about 7 m apart, and they go from 7,506 triangles down to cards of 24 to 40.

## Finding 1, a tolerance switches occlusion off for most objects

- The game tests each object against last frame's depth, and hides it only when what covers it is nearer by a tolerance.
- The tolerance is 0.06 for everything but trees, grass and small plants, which get 0.0005. Of 5,000 entries 2,386 carry 0.06.
- Depth is stored as 0.1 divided by the distance in metres. So 0.06 means only something within 1.67 m of the camera can hide an object, and 0.0005 means only something within 200 m.
- A model may carry its own tolerance, and 25 models do. The rest get the default from one place in the game's code, which writes 0.06 as an immediate at RVA 0x2129ea2 on stamp 0x6b22c5e3.
- The test also reads a coarse depth level, so a gap beside an object lets it through.

## Finding 2, the terrain has no culling worth the name

- The terrain is 512 tiles of 64 by 64 cells, 8,192 triangles each, in rings from 32 m to 2,048 m a side, out to more than 30 km.
- Its tiles have occlusion turned off and a box from 0 to 1,000 m high that grows with the tile, up to 64 km, so the view test keeps tiles that are nowhere near the view.
- Of the 207 tiles drawn, only 22 change a single pixel of depth when each is dropped in turn.
- Ten passes draw it, the shadows, the reflection probe, the texture feedback, the mirror and the two main ones, 10.2 million triangles and 2.95 ms in all. In the probe pass 222 tiles cost 0.37 ms for 97 pixels.
- The Nürburgring capture has no such terrain.

## Finding 3, plants run every vertex three times

- 619 main pass draws with 2.5 million triangles run three vertices per triangle, which means no vertex is shared. They take 2.98 ms of the main pass and 2.69 ms of the pre-pass.
- They are the trees, the grass and the bushes. Their models store a normal and a tangent per triangle, and everything else a vertex carries is the same at a shared corner.
- The depth pre-pass needs neither, so an index buffer of its own that shares corners would draw the same depth. In the models read it lowers the runs per triangle from 3.0 to between 0.7 and 2.4 before any reordering. Joined and reordered, the frame's own models fall from 2.0 runs per triangle to 0.9, which took 1.1 ms off the pre-pass in the replay with the same picture. `docs/research/ranked-methods-for-free-roam.md` ranks it against the rest.

## What a replay without the waste saves

Medians of 14 frames each, the settings alternating in one run. All of them give the same depth image, every pixel.

| Change | Pre-pass ms | Main pass ms | Both |
|---|---|---|---|
| The game as it is | 3.07 | 5.53 | 8.73 |
| Better occlusion rule, and only the 22 terrain tiles that show | 1.50 | 3.22 | 4.72 |
| The same with no safety margin and a finer depth level | 1.32 | 2.98 | 4.30 |

- Changing only the 0.06 to 0.0005 saves about 1.4 to 1.6 ms, and a rule in metres on a finer depth level about 3.3 ms.
- Dropping the hidden terrain tiles alone saves about 0.6 ms in these two passes. The other eight passes are not in the replay's change.
- The 22 tiles were known beforehand here. A shader that works them out from real tile heights will keep a few more.
- The better rule hides an object when the cover is nearer by 0.25 m plus half a percent. Something that moves away fast needs a wider margin, since the test uses last frame's depth.

## What else the frame shows

- The main pass draws with a depth test for equal, so nothing it shades was missed by the pre-pass. A second cull after the pre-pass, against this frame's own depth, can therefore never hide something visible.
- Three draws of smoke or dust cards near the camera shade 28 million pixels for 548 triangles and take 2.0 ms at this spot. Over a whole drive on 2026-12-17 that step took 0.31 ms.
- Parked cars at their last LOD keep 6,500 to 7,900 triangles each.
- Of 11,128 indirect draw calls 8,375 are empty, which costs 0.51 ms.
