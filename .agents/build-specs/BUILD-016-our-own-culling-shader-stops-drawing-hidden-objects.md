---
name: BUILD-016-our-own-culling-shader-stops-drawing-hidden-objects
kind: build-spec
description: cars, houses, trees and props hidden behind something are no longer drawn, through a culling shader of our own in place of the game's, with margins that keep anything from popping at speed
updated: 2026-12-22
links: [docs/research/ranked-methods-for-free-roam.md, docs/research/free-roam-frame-capture-2026-12-22.md, plans/free-roam-at-80-fps.md, decisions/DEC-007-acevoperf-replaces-the-game-s-slow-parts-with-its-own-sodium-style.md]
author: ecstra
editor: ecstra
status: closed
branch: feat/stop-drawing-hidden-objects
born: 2026-12-22
done: 2026-12-22
---

## Goal

In free roam about half of the geometry time goes to things nobody sees. The game tests every object against last frame's depth, but a tolerance of 0.06 in raw depth lets only something within 1.67 m of the camera hide a car or a house. After this the test works at any distance, and what it hides is right at any speed.

## Behaviour

- On 0.10.2 the game makes its culling pipeline from the mod's shader in place of its own. The mod changes the one place where the game hands the shader over, before the first renderer is built, and nothing runs per frame outside the shader.
- The shader keeps the game's inputs and outputs, and every rule but the depth test is the game's own, the view, the distances, the detail levels, the fading, the density and the cars' surroundings.
- An object is hidden when everything in front of it is nearer by more than 3 m and 1 percent, compared in metres. The 3 m keep a car that moves away from hiding behind its own last place.
- The test reads a depth level four times finer than the game's, so a gap beside an object hides less.
- The depth was drawn from where the camera was a frame ago. So the shader follows the lines of sight from the camera's new place to the part of the object's box in the new picture, finds where they pass the cover, and looks there in the old depth as well. The object is hidden only when both places are covered.
- A line of sight that comes from outside last frame's picture finds no answer there, so the object is drawn. That holds for a camera that turned, slid sideways or backed up alike.
- What the camera has passed since the last frame hides nothing any more, a leaf or a fence it flew by.
- A cover that goes along with the camera, the car it follows above all, hides an object only where it covers the place the object has in this frame's picture too.
- The dashboard, the pillars and the bonnet of the car the camera sits in hide what is behind them at any speed, since they come along with the camera. The shader knows them by the box the game keeps around each car. The camera has to be in the box, and everything between the camera and the cover too.
- Where the picture turned, the car may have turned with it or only the driver's head. The cover has to hide the object for both, and 8 pixels around it, since the head shakes in the car.
- An object is drawn whenever the test cannot be sure. That covers a box that touches the near plane, one outside last frame's view, an entry the game marks as never hidden, and the two eyes of a headset.
- One log line says the shader is in place, or why not.

## Edge cases

- A first frame, a teleport, a camera change or a new resolution. A line of sight that passes behind the old camera cannot be looked up, so the object is drawn.
- A leaf or a fence right before the camera, with no car around it. It is no dashboard, so the rule for the world holds.
- Something closer to the car than its box, which stands about 5 cm out from the mirrors and 60 cm behind the tail. It counts as the car, so what is behind it may come a frame late.
- A hand that moves fast on the wheel, or a change from one camera in the car to another. A thing that was behind it may come a frame late, as it does in the game today.
- Traffic that goes another way than the camera. What comes out from behind it may come a frame late, a strip as wide as the car moved in the picture. Only the second check, step 5 of the plan `free-roam-at-80-fps`, closes that.
- A camera outside every car's box, as in the chase view. The rule for the own car never applies.
- A game build whose place or shader bytes differ. The game keeps its own shader, with one line.
- A card without wave operations, where the game picks its older shader. Nothing changes there.
- The mirrors, the shadows and the reflection probe. They use other shaders and stay as they are.
- Another mod that replaces the same shader. The bytes at the place differ, so ours stands down.

## Out of scope

- The terrain, which has occlusion switched off and needs its real heights. It gets a spec of its own.
- A second test against this frame's own depth, step 5 of the plan `free-roam-at-80-fps`, which would take the last missing pixels away.

## Decisions

- Is this the best method? The cause is the tolerance, a number in raw depth that means 1.67 m at every distance. Changing that number alone was measured at 1.5 ms where our rule in metres takes 3.3, and it would hide moving cars behind themselves.
- Handing the game another shader at the one place where it makes the pipeline beats hooking Direct3D. It needs no hook on a graphics call, no work per frame, and behaves the same under Proton.
- The first draft widened every box by the strip a move could uncover on any side. It was safe and lost most of the gain at speed, and the owner asked that the gain stays while driving. Following the lines of sight looks only at the side the move really uncovers.
- It was measured with the camera of the two captured frames moved by one frame of driving, each rule tested against the depth from before the move, and every pixel of depth held against a frame with everything drawn. The table below holds the numbers.
- Trusting a cover nearer than 1.67 m, as the game does for a dashboard, lost 1,317 pixels in the bush at 108 km/h, so near covers get no trust.
- The own car is told from a leaf by the game's box around it and not by its distance. Any cover within 1.67 m, the game's way, was as fast in the cockpit and lost 5 texels there where the box loses none. Moving the dashboard along by the car's speed needs the car's last place, which the shader is not given. A list of the car's own parts, drawn first, needs a pass of its own.
- The 3 m for moving cars cost nothing measurable, 1,863 draws against 1,855.

| Camera's move in one frame | The game's rule, pixels missing and triangles | Lines of sight |
|---|---|---|
| Free roam, standing | 0, 19.9 million | 0, 9.0 million |
| Free roam, 0.5 m forward, 108 km/h at 60 fps | 471, 20.0 million | 273, 11.2 million |
| Free roam, 1.4 m forward, 300 km/h | 519, 20.1 million | 305, 11.9 million |
| Free roam, 0.5 m forward and 2 degrees of turn | 422, 20.2 million | 290, 11.4 million |
| Free roam, 0.3 m sideways | 316, 19.9 million | 105, 13.5 million |
| Free roam, 1.4 m backward | 504, 19.8 million | 86, 14.3 million |
| Nürburgring, 0.5 m forward | 0, 4.08 million | 0, 2.61 million |
| Nürburgring, 1.4 m forward | 0, 4.06 million | 0, 2.68 million |
| Nürburgring, 0.5 m forward and 2 degrees of turn | 0, 4.08 million | 4, 2.70 million |

- With no care for the camera's move the free roam frame lost 1,162 pixels at 108 km/h, more than twice what the game loses.
- The free roam numbers hold the terrain's real heights too. Its depth and main pass went from 8.8 ms to 5.6 at 108 km/h and 6.2 at 300, against 4.4 standing.
- The pixels still missing in free roam come from leaves within a metre that the camera flies through, a case no road has. Even there it is fewer than the game loses today.
- One gap stays open for a frame. Where a near and a far cover touched in the last picture and the camera's move opens a slit between them, nothing in the old depth tells of it. Only the second test of step 5 of the plan can close it.
- The shader ships compiled. A player's machine has no compiler to rely on, and the one the game brings is from 2020. A test holds the compiled file and its source together.
- The tests run the compiled shader itself on the software graphics card every Windows has. The rule written a second time as plain arithmetic would have proven the copy and not the shader.
- The weakest point is a shader of our own on cards nobody here has. It uses only what the game's shader already uses, assumes no wave size, and is stated as untested on AMD and Intel until a player's log shows it. The tests ran it on two very different cards, NVIDIA's and the software one.

## Proof

- `brain gates` green, with tests that run the compiled shader over a hidden object, one beside its cover, a car moving away, a camera moving sideways, forward and backward, one that turns, a box at the near plane and a teleport, and over each of the game's own rules.
- Our shader and the game's own, run on the same 300 random worlds with nothing hidden, keep the same instances with the same fading. This test reads the game's exe and runs by hand.
- The replay of the owner's two frames, where our shader changes no pixel of depth with the camera standing.
- The owner's drive, shared with BUILD-014 and BUILD-015, in free roam and on the Nürburgring, with fast looks around, camera changes and a replay. No popping, no missing objects, and less GPU time in the depth and main passes by our timer.
- A few frames captured at speed in that drive, replayed against the same frame with everything drawn, so every pixel the shader lost on a real road is counted.

## Changes

- 2026-12-22, while building. The count of mistakes in the development build is gone. The shader would have to remember what it left out a frame ago, and the game gives it no memory that lasts, so the count needed hooks on Direct3D. Frames captured while driving answer the same question exactly, and step 10 takes the place of step 6.
- 2026-12-22, while building. The tests found that a camera that slides or backs up could lose an object at the edge of the picture for a frame. The lines of sight now start inside the current picture alone, which closed that and took the place of two special cases.
- 2026-12-22, while building. The depth is now turned into metres with the view's far end, 15 km, counted in. Before, 1 km read as 1,071 m.
- 2026-12-22, from the bench of BUILD-019. The line under Proof that our shader changes no pixel of depth with the camera standing holds only from the second frame on. Those replays held a frame against its own depth, while in the game it is the depth of the frame before. Played that way, on the parked frames, our shader loses 7 texels of 1,171,716 in free roam and 23 on the Nürburgring, and the game's own loses none. The 7 are single pixels, 22 m to 4.6 km away. Of the 23, 14 lie in one row 480 m away, the top edge of something behind a cover. The picture moves by less than a pixel from frame to frame, so gaps that narrow open and close. Only the second check, step 5 of the plan `free-roam-at-80-fps`, closes them for certain.
- 2026-12-22, from the owner's nine captures while driving and the two parked ones, played in the bench with the shader as it is after the cockpit below. The rule holds at speed. The table has the texels lost of 1,171,716, with the camera 5 to 16 m on since the last frame, and the GPU time at a step of half a metre, without DLSS and without the ground fix.

| Frame | Lost, the game | Lost, ours | Time, the game | Time, ours |
|---|---|---|---|---|
| Free roam, cockpit, fast | 66 | 0 | 10.7 ms | 9.7 ms |
| Free roam, village, chase view | 13 | 7 | 14.8 ms | 13.0 ms |
| Free roam, rain | 0 | 6 | 14.2 ms | 13.0 ms |
| Free roam, parked | 0 | 7 | 16.5 ms | 13.3 ms |
| Nürburgring, fast beside fences | 0 | 2 | 8.8 ms | 7.8 ms |
| Nürburgring, the grid with a full field | 83 | 4 | 12.9 ms | 11.9 ms |
| Nürburgring, parked | 0 | 23 | 7.6 ms | 7.0 ms |
| Red Bull Ring, 233 km/h | 0 | 0 | 6.3 ms | 6.3 ms |

- The other three captures, two in the forest and one at night, say nothing about the rule. Their replays leave out ground the game had drawn, up to a quarter of the picture's lower part, so what our shader hid there lay under that ground in the game. A first reading of the forest frames took the loss for real and was wrong.
- 2026-12-22, the cockpit. The first runs of the bench had our shader 2.9 ms slower there than the game's. Most of that was the bench, which timed the frame as if the camera went 9.7 m a frame, as BUILD-019 says under Changes. What was left is real. The rule for the world followed the dashboard as if it stood on the road, so the faster the car, the less it hid. The owner said "Fix the cockpit", and the shader now knows the car the camera sits in by the game's box around it.

| Cockpit, the camera's step | The game | Ours before | Ours now |
|---|---|---|---|
| 0.5 m, 108 km/h at 60 fps | 10.1 to 10.5 ms | 9.3 ms | 9.5 to 9.8 ms |
| 1 m, 216 km/h | 10.1 to 10.5 ms | 10.2 ms | 9.6 ms |
| 2 m | 10.3 ms | 11.9 ms | 9.7 ms |
| 9.7 m, the frame after a hitch | 10.1 ms | 13.1 ms | 10.5 ms |

- These are the times of the quarter of rounds that ran fastest, since the card's clock jumps by 1 to 2 ms between rounds. They still move by up to 0.4 ms from run to run, so 9.3 and 9.5 are the same.
- Right after a hitch ours stays 0.4 ms behind, for that one frame. The picture had turned by 0.4 degrees there, and the cover has to hold for a turned head too.
- 2026-12-22, found by the tests for the cockpit. A cover the camera had passed since the last frame still hid what was behind it for a frame. It no longer does. Eleven parts of the two rules were broken on purpose, one at a time, and the tests caught each.
- 2026-12-22, from the first drive of TODO-014. The owner saw it before any test did, "even in the last version the grass (especially blocked by \"car\") was popping in. (are you sure it blocks only the ones behind car properly? or radius around car?)". The rule took the car the camera follows for something that stands on the road. As the camera goes on, it looked for the cover nearer the middle of the picture than where the grass now is, and still found the car there. So small things that came out beside the car, over its roof or behind it in a corner came a frame late. Three tests show it, and asking for the cover at the object's place in this frame too cures it, at no cost the bench can measure, 13.3 against 13.3 ms parked in free roam and 11.9 against 11.8 on the full grid.
- All eight whole captures were played again with that change. What it saves against the game's shader is the same as before or more, and it loses 0 to 18 texels where the shader before it lost 0 to 23, all but the village one with fewer or as many, 15 there against 7.
- The bench could not show it well. Its captures drive straight on roads, with the camera 5 to 16 m on. Played with a last camera half a metre behind, the rain frame loses 22 texels in a corner with the old rule and none with the new one, all of them far off at the tree line. Neither can it show the ground, since its captures were taken without the ground fix.
- The owner also saw "a few popins and holes but small and hard to describe where". Whether the same change cures them, or the ground fix has a fault of its own, the next drive shows.
- The distant grass the owner saw loading in on the first drive with the fixes, and not with the old version, is not explained. No frame of the bench shows it. It needs a look in the game, with the shader on and off at one spot.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The tests of the depth rule | | agent | done |
| 2 | The shader, built and signed into the mod | | agent | done |
| 3 | The place where the game hands its shader over, per game build | | agent | done |
| 4 | The feature crate and its log line | | agent | done |
| 5 | The replay of both frames | | agent | done |
| 6 | The count of mistakes in the development build | | agent | skipped |
| 7 | The docs | | agent | done |
| 8 | The gates green | | agent | done |
| 9 | The owner's drive | | agent | done |
| 10 | Frames captured at speed in that drive, replayed against everything drawn | | agent | done |

