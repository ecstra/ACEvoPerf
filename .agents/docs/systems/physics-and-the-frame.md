---
name: physics-and-the-frame
kind: doc
description: how the physics' steps of 3 ms and the traffic reach a frame on 0.10.2, what a car's data holds, how traffic is set on the ground, and what the mod changes in each
updated: 2026-12-26
links: [bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md, build-specs/BUILD-035-cars-and-the-world-stand-where-they-are-at-the-frame-s-own-moment.md]
author: ecstra
editor: ecstra
---

Read on 2026-12-25 from the 0.10.2 exe, stamp `0x6B22C5E3`, and measured in the launch `logs/steps-1-20261225/`. RVAs from the exe's base.

## The physics' thread

- The physics has a thread of its own, `0x158F4C0`. As long as the clock is past the end of its last step, it makes the next one, 3 ms long, and gives it the time at which it ends. So a step is made as its 3 ms begin, and what it leaves lies ahead of the clock.
- Until the next step is due the game has the thread go round from `0x158F5A0` to `0x158F933` and read the clock, with no rest but in a pause. That took 99 percent of a core in a drive. Since BUILD-047 `acevo-physics-rest`, through `physics_wait` in `acevo-hook`, has it sleep on Windows' fine timer for most of that time, and it wakes 0.2 to 1.5 ms early by what the last sleeps ran over.
- A step takes some 0.8 ms to work out, 1.7 ms in 1 of 100, and up to 19 ms in a stutter. While driving every step came 3 ms after the last, with none left out. Two to three times a minute one takes 9 to 18 ms, and a frame that comes meanwhile finds the car as old as that, BUG-028.
- **What holds a step up**, by the looks at its thread in the launch `logs/carried-1-20261225/`, 15 long steps while driving. In 12 of them the physics throws away solid shapes it no longer needs, thousands in one step. A task handed to it, `0x12AE200`, first takes each `InstancedCollisionCapsuleODE` out of the world and then deletes it, `0x28109B0`, with its `dxQuadTreeSpace` and every `dxGeom` in there, one by one, `0x281AAF0`. The shapes are upright capsules, most likely tree trunks, which is not checked. In the other 3, each right after a pause, it waits for a lock at `0x23617DC` that another thread holds.
- What the mod does about it since BUILD-039. `acevo-old-shapes`, through `old_shapes` in `acevo-hook`, stands where each group is deleted, `0x12AE280`, and hands it to a thread of the mod's own. The game deletes outside of the physics' lock, and a group owns all it deletes. The one thing groups share is a spare block of memory the physics engine keeps, which it takes and puts back by an atomic exchange. A group that is still in the world, its byte at `+0x40` set, is deleted right there. Meshes and boxes, `InstancedCollisionMeshODE` and `InstancedCollisionBoxODE`, go the same way.
- The physics makes no step while both the byte at `+0xF4`, whether it may be paused, and the one at `+0x2E34`, whether it is, are set. `0x1582CD0` answers that, and `0x158D580` and `0x1594D70` set the second one on and off. In a replay it stands still all the time, and in a pause its first frame comes some 70 to 80 ms after the last step.
- In the controller, the length of a step in milliseconds is an `f32` at `+0xF0`, the physics' own time at `+0x170`, the end of the step under way at `+0x190` and how much of the physics' time goes by in as much of the clock's at `+0x198`, all three `f64`.
- After each step, under the lock at `+0x2BE8`, `0x2529A00` writes all cars into the list at `+0x108`, `0xB28` bytes each, and the time of the step goes to `+0x120`. In free roam there is one car, the player's. The traffic is no part of it.

## A car's data

`0x2490B00` writes it. This is what is known of its `0xB28` bytes.

| At | What |
|---|---|
| `+0x14` | The body's matrix, three axes and the place as rows of four `f32` |
| `+0x54` | Four matrices of what the wheels hang on |
| `+0x154` | Four matrices of the wheels, which turn |
| `+0x2C8` | The speed in the world, metres a second |
| `+0x2D4` | The body's place once more |
| `+0x2EC` | The turning along the body's own axes, radians a second |
| `+0x2F8` | The turning in the world |
| `+0x5D0` | Where the four tyres touch the ground |
| `+0x600` | The direction of the ground under each |

The speed and the turning are the ones the step moved the body by, so the way between two steps is exactly the speed at the later one times 3 ms, to 0.19 mm in the middle over 99,477 steps.

## The frame loop

- The loop is `0x79D200`. At its top `0x126C750` reads the clock and works out how long the last frame took, at most 0.2 s, and evens it out where the byte at `+0x34` of the clock's object is set, which it was not. The time lands on the loop's stack at `+0x58`, in the world's time at `+0x5C` and in a replay's at `+0x60`. The traffic and all else that is animated goes by it.
- Then the start of the frame, `0x1F1C0D0`, sleeps for Reflex, `0x1F01290`, and waits for the card. That took 0.4 to 0.7 ms in the middle, over 3 ms in 8 to 13 of 100 frames and up to 8 ms in 1 of 100.
- After that, at `0x79E4E1`, the loop asks for the cars. `0x157ED70` takes the lock and `0x12B0150` copies the list and its time out. That is the only place where the picture gets them.
- So the game shows the cars and with them the camera on a whole step, and the traffic by a clock read before the wait.

## The traffic on the ground

- The traffic drives along ways of its own, worked out by the frame loop and not by the physics. Once a frame `0x9B9EF0` goes over all of it, called at `0x9E6E35` for a server's traffic and at `0x9E74D6` for the game's own.
- A car within 50 m of the camera is set on the ground by a ray from above, blended in over the first 10 m. The ray is asked for at `0x9BBB45` and answered on the physics' thread by `0x989090`, so its answer serves the next frame.
- The answers stand in a list at `+0x1FA0` of the world, found by the car's number, under the lock at `+0x1F50`. An answer goes only when its car does, `0x9BA1C7`, and no ray is asked for beyond 50 m. So a car that comes near again finds the ground of its last visit, BUG-028.
- Since BUILD-036 `acevo-traffic-ground`, through `traffic_ground` in `acevo-hook`, stands at the look up, `0x9BAF8D`, and at the answer, `0x989200`. The look up finds nothing until an answer has come on the car's present visit, and the car keeps to its own way for that frame. One that misses two frames or fewer at the edge is still on the same visit.

## What the mod does for the frame's moment

Since BUILD-035 `acevo-own-moment`, through `frame_moment` in `acevo-hook`, does two things.

- It stands at the reading of the clock right after the wait, `0x79E032`, and writes the time between two such readings over the three on the loop's stack.
- It stands at the copying of the cars, `0x157EE7E`, and moves the frame's own copy of each car by its speed and turning to that same moment. That is a step at most back, and since BUILD-038 up to 45 ms ahead, which carries the car and the camera over a stall of the physics. Where the physics is paused or stands for over 200 ms, and until its next step, it is a step at most ahead too. The body, the wheels, what they hang on and the tyres' places on the ground move as one. The physics' own list is not touched.
- The wheels' own turning stays on the whole step, as the game has it.
