---
name: BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates
kind: bug
description: things in free roam jump to another place for a moment and back, far more often after any graphics change until the game is quit, and more the lower the frame rate
updated: 2026-12-24
links: [bugs/BUG-008-textures-sharpen-late-and-shift-sideways-in-free-roam.md, bugs/BUG-013-some-traffic-cars-slide-with-still-wheels-and-vanish-after-a-crash.md, bugs/BUG-017-things-show-in-the-wrong-place-and-shape-after-a-jump-then-pop-right.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-24
---

## Problem

The owner on 2026-12-24 at 21:04, after supersampling at 150 percent and back. "after the switch back, the texture issues (it spawning in wrong place and popping into the right place, cars going up and down randomly) happened a lot more often."

At 21:20, after 200 percent and back in the next launch. "at low fps, the texture issues (houses, roads, cars, etc... location snapping) happens a lot more than higher fps and after switch-back, the cars are still flashing their location way way more than without switching at all."

## Evidence

- Seen in two launches in a row, one with the code of the shared model memory and one with the fix of BUG-026 on top.
- At 20:34 the same day, with the card standing still for 180 ms every 5 s, "every stutter shifted the textures side to side before settling".
- Of the textures on the screen 0.6 to 0.9 a second got finer before a change, 1.6 at 150 percent, 2.0 at 200 percent and 1.2 to 1.4 after the way back. That is a part of the popping and says nothing of the cars.
- In the second launch models were also short of memory after the way back, BUG-027, which makes houses and roads change their step more often. In the first launch they were not, and he saw it there too.
- The frame rate came back to within 2 fps of what it was both times, so a low frame rate is not what is left after the change.

## Cause

Not known. It gets worse with longer frames and stays after the renderer was built again. Two places fit that and neither is checked. One is where the game keeps each moving thing's place of the frame before, which DLSS goes by. The other is how it works out a car's place between two steps of its physics.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Pictures of the replay before a graphics change and after it in one launch, held against each other, to see whether it shows there and what moves | | agent | pending |
| 2 | The buffers of the last frame's places, read from the game's code around the making of a renderer | | agent | pending |
| 3 | A fix spec for the owner's ack | | agent | pending |

