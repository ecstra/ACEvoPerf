---
name: BUILD-043-only-triangles-that-can-show-go-through-the-main-drawing-step
kind: build-spec
description: a check on the graphics card between the depth pass and the main pass that leaves out every triangle this frame's own depth hides, so trees, grass and houses cost only what is seen of them
updated: 2026-12-26
links: [plans/free-roam-at-80-fps.md, docs/research/where-the-corners-go.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/a-stable-80-fps
born: 2026-12-25
done: 2026-12-26
---

## Goal

The main drawing step runs millions of corners for triangles nobody sees, since a tree with one leaf in view is drawn whole. After this it draws only the triangles that may show. The picture stays the same, and the frames with many trees and houses get faster.

## Behaviour

- After the depth pass, and before the main pass, a compute shader of the mod's own tests every triangle of the main pass against the depth this very frame has drawn. What may show goes into a list of the mod's own, and the main pass draws that list in place of the model's.
- A triangle is left out only when no part of it can show. That is when it lies outside the picture, when it covers no pixel's middle, or when everything in front of it is nearer than its nearest corner.
- The game's own shaders, materials and light stay. Each corner is worked out as before, so it lies on the depth it drew itself.
- First come the things drawn in many places, the trees, the grass, the parked cars and props. Then the things that stand once, the houses above all, then the cars that drive and the ground.
- One log line says the check is in place, or why not. The summary at exit says how many triangles were tested and how many were left out.

## Edge cases

- A plant that sways. The check gives it room by the wind the game itself draws the frame with, 30 cm on a calm day and over 2 m in a storm, up to where the game's wind ends, 250 m, and none beyond.
- A model of fewer than 64 triangles. It is drawn whole, since it costs little and may stand there a thousand times.
- A model with its indices in 32 bits. It is drawn whole, TODO-029.
- MSAA, or a headset with both eyes in one pass. The check gives every draw back to the game and says so in one line, TODO-029.
- A graphics driver that leaves the check's work out, as vkd3d-proton does on some. The check finds nothing looked at, gives every draw back and is turned off with one line.
- A thing that turns to the camera by itself, some grass. It is drawn whole.
- More triangles than the list has room for. The draw is done as the game asked for it, whole.
- A first frame, a teleport, a camera change. The depth is this frame's own, so nothing can be a frame late.
- A new resolution or a graphics change. The mod's own depth levels and lists are made again.
- The mirrors, the shadows, the reflection probe and the picture for textures. They stay as they are.
- NVIDIA, AMD and Intel. The shader uses what the game's own culling does and assumes no wave size. A card that takes longer for the check than it saves is possible, so a development build has both times in the log.
- 6 GB of video memory. The lists take 16 MB and the levels 3 at the owner's picture, 11 at 2,560 by 1,440 and 22 at 3,840 by 2,160.
- A higher resolution. More pixels mean larger triangles, so less is left out and less is won. The levels grow with it.
- A game build whose places or bytes differ. The mod does nothing, with one line.
- Proton. vkd3d-proton has indirect draws with a count, and dispatches that change addresses where the driver has device generated commands, which the game's own trees need too. Read in its source, not tried.

## Out of scope

- The depth pass itself, which draws the same triangles. A check there has only the last frame's depth and needs a second round for what it got wrong. It is the next spec if this one pays in the game.

## Decisions

- **Is this the best method?** The cause was measured in three captured frames, `docs/research/where-the-corners-go.md`. In a village two thirds of the main pass is corners, and four of five triangles it draws cannot show.
- A second test of whole objects was the plan until now. It takes 8 of 100 corners, so it is out.
- A test of pieces of 64 triangles would need no list of triangles. It leaves 61 of 100 where single triangles leave 19.
- Coarser trees sooner were weighed. The picture would change, and he sees that already as things popping.
- A renderer of our own that shades each pixel once was weighed. It would win the most and means writing every material of the game again.
- The check in front of the depth pass alone was weighed. It has only the last frame's depth, so it can miss something for a frame. The one behind it cannot.
- **The weakest point** is what it wins in the game. The bench says 0.8 ms in a village and in the rain and 0.3 in the cockpit, and he needs about 2.5. So this is the first of several steps. The second weak point is the hook at the one place where the game draws, on several threads at once.

## Proof

- Tests of the shader on the software card, a triangle behind a wall, beside it, half behind it, at the edge of the picture, swaying, turned to the camera and smaller than a pixel, and a list with no room.
- The bench with it on and off in turns, every picture the same but for the noise, and the time won in at least the village, the rain, the cockpit and a forest.
- `brain gates` green.
- The owner's short replay with and without it, the frame rate by place and the same pictures.
- A drive of his with traffic.
- What only other machines can show is AMD, Intel and cards of 8 GB and up, TODO-018.

## Changes

- 2026-12-25, 23:05. **It wins far more in a forest than in a village**, 3.4 ms where the owner had 50 fps and 2.0 with traffic at speed, on the bench at 1,387 MHz. So the weakest point above is less weak, and what is left of it is the game itself.
- **The room for the wind follows the wind.** 15 cm lost leaves in the rain, and 2 m cost the forest half a millisecond.
- **The check takes its numbers from the pass**, the matrices, the wind, the depth and the places of the things, all by the addresses the game draws with. So the mod reads no camera of its own, and nothing can be out of step with the corners.
- Where a draw needs more commands than its share, it is drawn as the game asked, by a second draw whose number the check sets to nought or one.
- 2026-12-26, 00:02. **The share follows what the model asked for a few frames ago.** Equal shares left a fifth of the forest's draws unchecked and took twice the memory.
- **The check draws nothing before one frame was seen going to the card the whole way**, so a game that sends its lists past the mod keeps its own drawing.
- What stands once, the cars that drive and the ground, step 7, wait for the owner's drive with what is built, since that says first whether the way pays in the game. Counted in the 50 fps forest they are small there, 0.15 million corners for what stands once and 0.76 for the cars, of 14.05 in the main pass. The depth pass has 12.66 million, 9.97 of them trees, and shades their pixels eight times over, so it comes before step 7 if the drive looks like the capture.
- 2026-12-26, 08:51. **It works in the game**, 58.3 to 62.6 fps in the owner's forest and no difference he could see, `docs/research/where-the-corners-go.md`. The list of corners has to grow, since one frame came to 1.6 of its 2.1 million words. The replay with and without for the pictures is still to come.
- 2026-12-26, 11:22. **BUILD-044 took its place.** The main pass now draws what the two looks before the depth pass found, and the check of its own is gone. The replay with pictures was made with that. Step 7, what stands once, the cars that drive and the ground, is its own work now, TODO-030.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | A capture of a forest with traffic and the mod's fixes on, from the owner | | agent | done |
| 3 | The game's places read and proven, the draw, the index buffer, the submit, the depth and the view | | agent | done |
| 4 | The shader and its tests | | agent | done |
| 5 | The hook and the lists, first for things in many places | | agent | done |
| 6 | The bench on and off in turns | | agent | done |
| 7 | Things that stand once, cars that drive and the ground | | agent | skipped |
| 8 | The owner's replay and drive, with and without | | agent | done |
| 9 | The docs, and the gates green | | agent | done |

