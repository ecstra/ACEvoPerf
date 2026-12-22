---
name: BUILD-016-our-own-culling-shader-stops-drawing-hidden-objects
kind: build-spec
description: cars, houses, trees and props hidden behind something are no longer drawn, through a culling shader of our own in place of the game's, with margins that keep anything from popping at speed
updated: 2026-12-22
links: [docs/research/ranked-methods-for-free-roam.md, docs/research/free-roam-frame-capture-2026-12-22.md, plans/free-roam-at-80-fps.md, decisions/DEC-007-acevoperf-replaces-the-game-s-slow-parts-with-its-own-sodium-style.md]
author: ecstra
editor: ecstra
status: draft
branch: feat/stop-drawing-hidden-objects
born: 2026-12-22
---

## Goal

In free roam about half of the geometry time goes to things nobody sees. The game tests every object against last frame's depth, but a tolerance of 0.06 in raw depth lets only something within 1.67 m of the camera hide a car or a house. After this the test works at any distance, and what it hides is right at any speed.

## Behaviour

- On 0.10.2 the game makes its culling pipeline from the mod's shader in place of its own. The mod changes the one place where the game hands the shader over, before the first renderer is built, and nothing runs per frame outside the shader.
- The shader keeps the game's inputs and outputs, and every rule but the depth test is the game's own, the view, the distances, the detail levels, the fading, the density and the cars' surroundings.
- An object is hidden when everything in front of it is nearer by more than 3 m and 1 percent, compared in metres. The 3 m keep a car that moves away from hiding behind its own last place.
- The test reads a depth level four times finer than the game's, so a gap beside an object hides less.
- The shader works out how far the camera moved since that depth was drawn, from the two matrices the game gives it. It widens each box by the strip such a move can uncover, so nothing that comes into view is missing for a frame.
- An object is drawn whenever the test cannot be sure. That covers a box that touches the near plane, one too large for the coarsest level, one outside last frame's view, and an entry the game marks as never hidden.
- One log line says the shader is in place, or why not.

## Edge cases

- A first frame, a teleport, a camera change or a new resolution. The camera's move is large, so the strip covers the box's surroundings and nearly everything is drawn for that frame.
- A game build whose place or shader bytes differ. The game keeps its own shader, with one line.
- A card without wave operations, where the game picks its older shader. Nothing changes there.
- The mirrors, the shadows and the reflection probe. They use other shaders and stay as they are.
- Another mod that replaces the same shader. The bytes at the place differ, so ours stands down.

## Out of scope

- The terrain, which has occlusion switched off and needs its real heights. It gets a spec of its own.
- A second test against this frame's own depth, step 5 of the plan `free-roam-at-80-fps`, which wins back what the strip gives away at speed.

## Decisions

- Is this the best method? The cause is the tolerance, a number in raw depth that means 1.67 m at every distance. Changing that number alone was measured at 1.5 ms where our rule in metres takes 3.3, and it would hide moving cars behind themselves.
- Handing the game another shader at the one place where it makes the pipeline beats hooking Direct3D. It needs no hook on a graphics call, no work per frame, and behaves the same under Proton.
- The strip for the camera's move is what keeps this right at speed, and it costs. On the free roam frame of 2026-12-22, with leaves half a metre from the camera, the replay took 20.06 ms with the game's rule, 15.26 with ours at a standstill, 17.14 at 0.5 m a frame, which is 108 km/h at 60 fps, and 19.35 at 1.4 m, which is 300. Those numbers hold the terrain and shared corners of the later steps too. The Nürburgring frame took 8.75, 8.24, 8.28 and 8.50 ms.
- Leaving the strip out would keep the whole gain at speed. The game takes that risk for its trees and grass today. It stays in, since an object missing for a frame is the fault players report most about such mods, and the second test is the right way to win it back.
- The 3 m for moving cars cost nothing measurable, 1,863 draws against 1,855.
- The weakest point is a shader of our own on cards nobody here has. It uses only what the game's shader already uses, assumes no wave size, and is stated as untested on AMD and Intel until a player's log shows it.

## Proof

- `brain gates` green, with tests of the shader's depth rule as plain arithmetic, over a hidden object, one beside its cover, a car moving away, a camera moving sideways and forward, a box at the near plane and a teleport.
- The replay of the owner's two frames, where our shader with the game's rule draws exactly what the game draws, and with our rule changes no pixel of depth.
- A development build counts mistakes while driving. Each frame's test says what was visible in the last one, so an object the last frame left out and this one finds visible was left out wrongly. The count goes to the log every 10 s.
- The owner's drive, shared with BUILD-014 and BUILD-015, in free roam and on the Nürburgring, with fast looks around, camera changes and a replay. No popping, no missing objects, a count of mistakes near zero, and less GPU time in the depth and main passes by our timer.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The tests of the depth rule | | agent | pending |
| 2 | The shader, built and signed into the mod | | agent | pending |
| 3 | The place where the game hands its shader over, per game build | | agent | pending |
| 4 | The feature crate and its log line | | agent | pending |
| 5 | The replay of both frames | | agent | pending |
| 6 | The count of mistakes in the development build | | agent | pending |
| 7 | The docs | | agent | pending |
| 8 | The gates green | | agent | pending |
| 9 | The owner's drive | | agent | pending |

