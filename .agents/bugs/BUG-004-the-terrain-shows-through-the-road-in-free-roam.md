---
name: BUG-004-the-terrain-shows-through-the-road-in-free-roam
kind: bug
description: patches of blurry ground show over the road surface in free roam, with stepped edges, at the 21:14 roundabout
updated: 2026-12-24
links: []
author: ecstra
editor: ecstra
status: open
severity: bug
area: graphics
reported: 2026-12-13
---

## Problem

In free roam the terrain's ground shows through the road in irregular patches, with a blurry ground texture over the asphalt and the road's edge lines. The owner saw it on 2026-12-13 at 21:14 at a roundabout near a parking area, on the reference machine at Ultra view distances, with the pool diagnostics build.

## Evidence

- The owner's Steam screenshot of 21:14:58 shows patches of gravel coloured ground laid over the road ahead of the car and around a traffic car, with sharp stepped edges, and the ground's texture there low resolution. It is kept with the launch's logs in `logs/pools-1-20261213/`.
- The 0.10 changelog lists collision masks for terrains that overlap road meshes in free roam and extended road and terrain visibility in the main view, so the terrain meeting the roads is known ground for the game.
- The terrain sets its `lod_factor` to 3.0, so a coarse terrain level may rise above a road mesh near the camera. That is a guess.
- 2026-12-22, 0.10.2 under PIX with the player build of 50def09, which has none of the four drawing and memory fixes, session `captures-2-20261222`. The owner saw the ground over the road again, in a village, with traffic cars sunk into it to the rims, some of them sliding along with wheels that do not turn. "when the road actually loads, it pushes me and all cars above and removes the ground being shown below". So the road's surface comes in late, and the ground stands in for it until then. The hang fix found 330 texture loads waiting at once in that session, and the road may wait behind them, a guess BUG-012 holds.
- The owner did not see it in the drive of the same day with the four fixes on. One drive is too little to say they help.
- 2026-12-23, a free roam replay, session `replay-2-20261223`, with a screenshot of the owner's. After a jump the road was missing altogether, and the car drove on the ground below it, which carries a blurry picture of the road and no grass. "There is a layer of the ground below the road thats just grassland without the grass." Up to 4,890 loads were open after the jumps, and it took 39 s until all were done. At the start of the replay the same showed for about 7 s, while 2,023 loads were open. So the road is an object of its own that comes in late, and the ground below it is always there. That speaks for the late road and against a ground that rises above it.
- 2026-12-23, the same replay with every fix left out, session `crash-a-no-fixes-20261223`. "for the first few seconds it loads the dummy ground, then nothing, then grass, then road?" His screenshot shows no ground at all near the car, black below and the sky's colour further off, with trees, people and parked cars in their places. So the order is the game's own and none of the fixes' doing. The ground goes away for a while in it, which nothing explains yet.
- 2026-12-24, the jump test in the same replay with five of the six fixes left out, session `entries-1-alone-20261224`, with two screenshots of the owner's. Holes in the ground and in the road's verge, blue above the horizon and black below, so the sky shows through. "those holes are loading in (except the starting, it sometimes doesnt lod the thing and keepts it black". The texture pool was full 28 to 50 percent of the time and 5,251 first loads gave up, so a square of the ground or a piece of road may never have had its first detail. That is the same missing ground as on 2026-12-23, and it explains why it stays, but not why it goes away for a while where the pool has room.
- 2026-12-24, 12:08, the owner's drive played as a replay with every fix left out, session `pass-2-no-fixes-20261224`, with his screenshot from about second 130, under the footbridge before the roundabout. The paving of the traffic island and of the footpath is black, sharply along its kerbs, with a few tufts of grass standing on it, while the road, the lines and everything else is right. At the same second of the pass with every fix on, session `pass-1-every-fix-20261224`, picture `0130000.bmp`, both are there. No jump was made, so it shows in a plain drive too.
- The same launch, 12:12, his screenshot `blue-pavement.webp` from about second 39, in the village. The pavements on both sides are flat and pale blue with no pattern, where pictures `0038000.bmp` and `0040000.bmp` of the pass with every fix on show brown paving stones. "im sure the pavements were not this color before?"
- Both fit a texture that never came. The pool of 1,024 MB was full, and the log says "first loads give up too and a texture may stay missing" at 12:06:10, 12:08:08 and 12:11:45, the last two 14 and 41 s before the screenshots. With every fix on the pool had 1,222 MB, and no load gave up in the whole pass.
- The owner on the same run at 12:15, "A lot of textures colors are wrong in this run, ultra neon green grassland in roundabouts, green fences at some places, etc... It appears to be fixes when i entered the highway". The pass's pictures show the pale blue pavement from second 38 to 54, and the paving at second 130, black one run before, is there in this one. So which textures are missing changes from run to run. Loads waited on the full pool all the time from second 100 to 120 and half of it up to 140, in the built up part, and hardly on the highway after it. So the wrong colours go with the full pool in time and place.
- The pictures of the two passes hold what he saw. The roundabout's grass is bright green at 2:18 in one of the two, the tunnel at 2:28 has black walls with a green fence beside it, and lane markings are gone in many places, among them 0:52 and 2:12 to 2:16. All of it is right in the two passes with every fix, where no load gave up.
- **That giving up is the mod's own.** The guard against the hang, `acevo-tile-wait`, cannot be left out, and it lets a first load go after 20 s on a full pool. The game without the mod would keep the load waiting, with the texture late and the hang of BUG-001 possible. So these two are not the game's own picture for sure, and what the paving looks like without the mod at all is not seen yet.
- 2026-12-24, 16:14, free roam at 2986, 5379, session `order-2-20261224`, picture `ground-came-up.webp`, the test build with the ground in parts and the textures' order. In the owner's words "I stayed in one spot too long and the ground came up and ruined textures... Oh wait. its coming up in a lot of places after a while in free roam". The ground lies over the road and the pavement on both sides of the car, up to a straight line some metres ahead, and road shows through it in places. A manhole cover still lies on top.
- So the road had been there and went under later, with the car standing. No line in the log speaks of it. The mod's own loads of ground went on before and after, none of them failed, and the ground never waited for room. While the car stood, from 16:14:02 to 16:14:32, the mesh streamer's two counters both went up by about 133, which may be models that come and go.
- The ground's file at that spot has no holes under the road. Its second level lies up to 4 cm above the finest within 16 m, the third up to 15 cm and the fourth up to 24 cm. So a coarser piece of ground than the finest near the car would come through a road, and so would a coarser model of the road. Which of the two it is, is not recorded.
- The ground's vertex shader leaves out a corner whose texel has bit 24 set, on the levels before the number at `TerrainParams` 1.w, so the map can have holes, only not here.
- The game draws a piece only where the square's satellite picture is loaded too, `0xC9FC73`, for the four finest levels its finest one.
- **2026-12-24, 17:10 to 17:13, a strong lead, session `order-3-20261224`, with the recorder of every piece of ground and road.** The ground did not come up in it. The finest ground was there around the camera in all 138 seconds, and for one of them 20 pieces of the second level were refused elsewhere.
- The mesh streamer loads the nearest models first and gives a coarser step to what no longer fits its budget. **It takes the distance of every road model from the middle of the map.** Over 303 readings of the replay the roads' distance was the camera's own distance from the world's origin, 40 m off in the middle. So the road under the car counts as 5 to 7 km away and is served after every tree and house.
- From 17:11:24 to 17:11:39 the budget was full, up to 27 loads were held back in a pass, and up to 34 roads of about 215 had less detail than the last frame asked for. The same showed for some seconds at 17:00 and 17:05 in the replay.
- So whenever the models' memory runs full the roads lose their detail first, and a coarser road sinks under the ground beside it. That fits the ground coming up after some minutes in one place. Not seen yet is one moment with both, the ground through the road and that road short of its detail.
- 2026-12-24, 17:28, the owner's picture `ground-came-up.webp` against the game's own files. The road under the car is one piece of 30 m with three steps of detail, 330, 66 and 22 triangles. Put in its place over the ground's heights, only the coarsest lies below the ground, from the car to a straight line across the road and with a jagged edge behind, as in the picture. No level of the ground reaches the finest road there. So the road went down, and the ground did not come up.
- Of 161 road pieces around that village none has ground over it at its finest step, 2 at the middle one and 56 at the coarsest, up to 42 cm in the worst tenth.
- In the launch with the recorder a road beside the car lacked detail for 5 s and one within 50 m for 10 s, all in the drive, and none fell to its coarsest. The ground did not come up in it.
- 2026-12-25, **far roads are covered in patches all the time**, `logs/tools/groundroad.py`, over 275 road pieces around the village and the heights in the game's file. The ground's third shape, drawn from about 290 to 800 m, covers 1.5 of 100 of the road, by 5 cm in the middle. The fourth, from about 480 to 1,630 m, covers 8, by 8 cm, and the fifth, beyond that, 22, by 13 cm. The two finest cover 0.1 at most. So a far road is broken up and comes together as one drives closer, on every card and with any amount of memory.

## Cause

A road piece near the car falls to its coarsest version when the memory for models is full, and that version lies below the ground in places.

- The game measures a model that is placed on its own from the camera to the middle of its box as the box lies in its file, `0x1FFFA38`, before the model is put in its place. The placed box is the function's own fifth argument and goes unused for this. All 220 roads in the snapshot of 2026-12-22 count as 5.8 to 6.9 km away, so they are served last.
- Since BUILD-027 the small pieces of models share their memory, and in the launch of 2026-12-24, 18:16, the budget held nothing back in 852 s of replay and free roam. A road piece lacked detail in 1 s of free roam, 18 s before. So it should show far less, and on a card with less memory it still can.
- The budget itself was past the nine tenths up to which the game loads anything finer in that snapshot. 213 models went without what they wanted there, 49 roads among them, the nearest 20 m away. With the right distance alone it would have been the same ones.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The owner notes where it shows and whether it changes with distance or settings, from the same spot | | agent | done |
| 2 | A cause from the terrain's level of detail around the roads | | agent | done |
| 3 | A fix spec for the owner's ack, or a note that it is the game's to fix | | agent | pending |

