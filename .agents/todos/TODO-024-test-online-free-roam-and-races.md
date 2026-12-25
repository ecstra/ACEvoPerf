---
name: TODO-024-test-online-free-roam-and-races
kind: todo
description: players report low fps, stutters and other faults in multiplayer free roam, and none of the mod's fixes has been tried online or in a race
updated: 2026-12-25
links: [build-specs/BUILD-035-cars-and-the-world-stand-where-they-are-at-the-frame-s-own-moment.md, todos/TODO-010-measure-a-full-grid-and-an-online-session.md]
author: ecstra
editor: ecstra
status: open
by: owner
area: stability
born: 2026-12-25
---

## What

The owner on 2026-12-25 at 11:21. "we really need to test online/races/multiplayer as well. Many of them complaining FPS and stutters and issues when in multiplayer in freeroam. Idk how we can test that, we will keep that to last."

Kept for last, on his word. How to test it is open.

- A race against the game's own drivers needs nobody else, and shows many cars of the physics at once. The first one is asked for with the launch of BUILD-035.
- Online free roam needs a server with other players on it. The development build records what it does there, and its files stay on the machine.
- Other players' cars come through the same list as the player's, `docs/systems/physics-and-the-frame.md`, and are written another way.

## Done when

A session of online free roam with other players and a race have each been recorded, what is slow or wrong there is filed, and every fix of the mod is seen working in both.
