---
name: how-the-game-draws-the-car-s-mirrors
kind: doc
description: how the game picks, plans, draws and smooths the pictures in the car's mirrors, and what the mod changes of it
updated: 2026-12-26
links: [build-specs/BUILD-046-the-ground-is-drawn-coarser-where-its-picture-is-small.md]
author: ecstra
editor: ecstra
---

Read on 2026-12-26 from the 0.10.2 exe, stamp `0x6B22C5E3`, and measured in the launches `logs/threads-1-20261226/` and `logs/oldground-1-20261226/`.

## The object with all mirrors

- The renderer has one, at `+0x428`. Its list of mirrors starts at `+0xB0` and ends at `+0xB8`, 0x358 bytes each. At `+0xF8` it holds a shift, zero as a rule, which `0x2027E30` takes over from the camera's object once a frame. The game adds it to the place of the view for the camera's place, at `0x20288B8`. Taken for that place itself it leads to the middle of the world.
- `+0x105` says that it is set up, `+0x106` that this view has the car's mirrors and `+0x107` that it has the one on the driving screen. Every step of the mirrors' work asks for these first.
- A mirror is in use where its byte at `+0x2F0` is set. Its matrix on the car starts at `+0x260`, so its place there is at `+0x290`. `0x2028320` puts the car's matrix behind it, which it gets in `r8`.
- `+0x258` is the view its picture is drawn from. That one stands off the mirror by the three numbers at `+0x2A0`, 0.8 m up and 2.5 m back where the car says nothing else, so it does not say where the mirror is.
- A view's matrix starts at `+0x2C`, and its place in the world is at `+0x5C`. The one the whole frame is drawn from is handed to `0x2028320` in `r9`. It is the app's at `+0x910` and its scene's at `+0x160`, the same in a full copy of the game's memory.

## Which views have mirrors

- `0xA6FD00` decides it for each frame, on the game's own thread, from the kind of camera at `+0x6C` and `+0x70` of what it is handed. Two kinds and two forms of a third have mirrors.
- **The view from behind the car is one of them.** Nothing asks how large a mirror is on the screen. In a captured frame each is 25 by 13 pixels of 1,443 by 812.
- A replay draws none.

## How often

- `0x2028320` has `0x2029030` plan the mirrors of the frame. It empties a set of bits at `+0x120`, one for each mirror, asks the game's planner how many are due, and sets that many, one after the other in a round. The steps that cull and draw ask for the bit at `0x20280C0`, so a frame without any is one the game knows.
- The planner, `0x1FA98A0`, is the renderer's at `+0x1D5E7C`. It has slots with a number of times a second, how many there are, the most a frame may have and what is left over. The first byte turns it on. The reflections on the car have slots of their own.
- The mirrors' slot is at `+0x30`. Unless the second byte is set, the game writes 60 divided by the mirrors in use into it before each asking. So a frame draws a mirror in 0.82 of all cases at 70 fps and in 0.95 at 62.
- `alternate_rendering` and `disable_smoothing` are settings of the player's. The step `mirror reproject` moves the last picture along between two drawings, in every frame.

## What it costs

- The picture is 768 by 192. In the last two minutes of the drive of 2026-12-26 at 16:15 the card spent 0.66 ms a frame on what is solid, 0.16 on what is not and 0.08 on the smoothing, besides the culling for it.
- Nearly all of it is corners, 1.3 to 1.5 million triangles of the ground alone.
- The smoothing takes some 0.06 ms in every frame and 0.23 ms more in one without a new picture, by the turns of `logs/mirrors-2-20261226/`. So a picture left out saves its 0.8 ms less that.

## What the mod does

- Since BUILD-049 `acevo-far-mirrors`, through `mirrors` in `acevo-hook`, stands at two calls. At `0x202837C`, where the game starts on the mirrors of a frame, it works out how far the nearest one in use is from the camera. At the asking within, `0x2029194`, it has the planner work with 20 a second in place of the slot's number where that is 3 m or more, unless the number is lower, and puts it back.
