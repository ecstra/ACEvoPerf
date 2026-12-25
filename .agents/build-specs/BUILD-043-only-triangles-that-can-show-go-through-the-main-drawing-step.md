---
name: BUILD-043-only-triangles-that-can-show-go-through-the-main-drawing-step
kind: build-spec
description: a check on the graphics card between the depth pass and the main pass that leaves out every triangle this frame's own depth hides, so trees, grass and houses cost only what is seen of them
updated: 2026-12-25
links: [plans/free-roam-at-80-fps.md, docs/research/where-the-corners-go.md]
author: ecstra
editor: ecstra
status: draft
branch: feat/a-stable-80-fps
born: 2026-12-25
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

- A plant that sways. The check gives 15 cm of room up to where the game's wind ends, 250 m, and none beyond.
- A thing that turns to the camera by itself, some grass. It is drawn whole.
- More triangles than the list has room for. The draw is done as the game asked for it, whole.
- A first frame, a teleport, a camera change. The depth is this frame's own, so nothing can be a frame late.
- A new resolution or a graphics change. The mod's own depth levels and lists are made again.
- The mirrors, the shadows, the reflection probe and the picture for textures. They stay as they are.
- NVIDIA, AMD and Intel. The shader uses what the game's own culling does and assumes no wave size. A card that takes longer for the check than it saves is possible, so a development build has both times in the log.
- 6 GB of video memory. The lists and levels take about 60 MB at first, to be brought below 30 before it ships.
- A higher resolution. More pixels mean larger triangles, so less is left out and less is won. The levels grow with it.
- A game build whose places or bytes differ. The mod does nothing, with one line.
- Proton. It needs indirect draws with a count, which the game does not use itself. That vkd3d-proton has them for this kind of command is to be read in its source before the hook is built.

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

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | pending |
| 2 | A capture of a forest with traffic and the mod's fixes on, from the owner | | agent | pending |
| 3 | The game's places read and proven, the draw, the index buffer, the submit, the depth and the view | | agent | pending |
| 4 | The shader and its tests | | agent | pending |
| 5 | The hook and the lists, first for things in many places | | agent | pending |
| 6 | The bench on and off in turns | | agent | pending |
| 7 | Things that stand once, cars that drive and the ground | | agent | pending |
| 8 | The owner's replay and drive, with and without | | agent | pending |
| 9 | The docs, and the gates green | | agent | pending |

