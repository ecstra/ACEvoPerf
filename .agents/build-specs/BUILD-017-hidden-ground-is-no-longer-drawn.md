---
name: BUILD-017-hidden-ground-is-no-longer-drawn
kind: build-spec
description: the free roam ground gets its real heights from the game's own files, so the game stops drawing ground nobody sees, in every view
updated: 2026-12-22
links: [plans/free-roam-at-80-fps.md, docs/research/ranked-methods-for-free-roam.md, docs/research/free-roam-frame-capture-2026-12-22.md, docs/systems/content-package.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/stop-drawing-hidden-ground
born: 2026-12-22
done: 2026-12-22
---

## Goal

The free roam ground is 512 tiles of 8,192 triangles, and the game draws 207 of them in the owner's frame where 22 show. It cannot do better, since it gives every tile a made up box, 1,000 m high at the smallest tile and 64 km at the largest, and leaves the ground out of its test for hidden things. Ten passes pay for it, the shadows, the probe, the mirror and the two main ones. After this every tile has its real lowest and highest point, and ground behind a hill is not drawn.

## Behaviour

- On 0.10.2 the game builds the list of its ground tiles once a frame and hands it over in one call. The mod stands at that call and gives each tile the height range of the ground in it, with a metre to spare on either side. The place, the size and the detail level stay the game's.
- The heights come from the game's own package, the `splatmap` files the ground itself is drawn from, read at the detail level the tile is drawn at.
- They are read on a thread of the mod's own, a tile when it first appears. Until its range is known a tile keeps the game's box and is drawn as today. The game never waits.
- The ground takes part in the test for hidden things, as every other object does.
- One log line says the ground is being measured, or why not. The summary at exit says how many tiles were measured.

## Edge cases

- A track with no such ground. The game never makes the call, and nothing is read.
- A square of the map with no file. Its tiles keep the game's box.
- A file that is not laid out as the mod knows, by its size and by what its header says of its format and levels. The whole feature stands down with one line, since a wrong height would make ground disappear.
- A teleport, where hundreds of tiles are new at once. They are drawn as today for the moments the reading takes.
- More new tiles than the thread's list holds. The rest are asked for again the next frame.
- A package that cannot be opened or read. The game's boxes stay, with one line.
- A game build whose places or bytes differ. Nothing is changed, with one line.
- Proton. It reads the file through plain file calls, the same there as on Windows.

## Out of scope

- Fewer triangles in the tiles that do show. The far ones are still finer than a pixel, which is work for a later step of the plan.
- Grass and trees, which have boxes of their own.

## Decisions

- Is this the best method? The cause is two lines of the game's own code. One gives the tiles a box of 0 to 1,000 m times their size, since nothing on the processor's side knows the heights. The other exempts the ground from the test for hidden things, since that box would be wrong for it. Real heights at the place where the list is handed over cure both, in every pass, with no hook on Direct3D and nothing added to the graphics card's work.
- Leaving the ground out of the shadows, the probe and the mirror would save 1.5 ms, and 2,147 pixels changed on screen. It hides the cost instead of the ground nobody sees, so it is out.
- A table of all heights made ahead would be derived from the game's content, which the mod never ships, and it would be wrong after a map update. Making it on the player's machine means reading 22.5 GB once. A tile at a time is a few megabytes a second at most.
- The game keeps one coarse level of the same files in normal memory for its plants and its physics. It holds only the squares nearby, lets go of them again, and knows nothing of the finer levels, so it cannot bound a tile exactly.
- The heights on the graphics card are out of reach without hooks on Direct3D.
- The weakest point is a wrong height, since ground that is there would vanish. It was checked on 2026-12-22 from the package. The file size fits the layout to the byte, 1,566 blocks of 64 KB in 8 levels. The owner's camera stands 2.5 m above the height read under it, at the three finest levels alike. The heights at the seam of two squares are equal. In the replay real heights changed no pixel of depth. The ground's shader takes each corner's height from one texel, with no smoothing that could rise above it. Of the 514 tiles in the owner's frame 502 had the same range on the graphics card to the last bit, and in the other 12 the game had not loaded a block of the texture yet.
- Measured in the replay, parked and without DLSS. Heights alone took 18.87 ms to 18.24, and with the occlusion rule used on the ground too it was 14.81. The gain while driving is in the table of BUILD-016, whose free roam rows hold the real heights.

## Proof

- `brain gates` green, with tests of the height range of a tile at each level and across the blocks of a file, of the search in the package's table, of the list of tiles with some known and some not, and of every way a file can be wrong.
- The ranges the code reads from the real package, held against the heights the replay's own test read on the graphics card for all 514 tiles of the owner's frame.
- The shared drive of BUILD-014 to BUILD-016. No hole in the ground anywhere, on hills, bridges, tunnels and at the edge of the map, after a teleport and in the mirror, and less GPU time in the depth, main, shadow and probe passes by our timer.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The package reader moved out of the tools into the crate both can use | | agent | done |
| 2 | The tests of the height ranges and the tile list | | agent | done |
| 3 | The heights, read and measured on a thread of the mod's own | | agent | done |
| 4 | The two places in the game, the list's call and the exemption | | agent | done |
| 5 | The feature crate, its log line and its line in the summary | | agent | done |
| 6 | The ranges held against the replay's | | agent | done |
| 7 | The docs | | agent | done |
| 8 | The gates green | | agent | done |
| 9 | The owner's drive | | agent | done |

