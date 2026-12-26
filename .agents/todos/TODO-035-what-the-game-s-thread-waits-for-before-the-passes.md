---
name: TODO-035-what-the-game-s-thread-waits-for-before-the-passes
kind: todo
description: with more threads that draw the longest thing left on the game's own thread is a wait of 2.5 to 3 ms a frame for the update of the world, and which job it waits for is not known
updated: 2026-12-26
links: [build-specs/BUILD-047-the-game-s-own-thread-no-longer-caps-a-drive.md, docs/systems/the-game-s-threads.md]
author: ecstra
editor: ecstra
status: done
by: agent
area: performance
born: 2026-12-26
done: 2026-12-26
---

## What

From the owner's drive of 2026-12-26 at 15:05, `logs/threads-1-20261226`, by the recorder of steps.

- The drawing step `0x8FD650` calls `0x9D7780` through a pointer at `0x8FD7D5`, behind the stamp `8FD7BF`. That part takes 3.1 ms a frame with 5 threads that draw and 2.8 with 10, so it hardly gets shorter with more of them.
- In the looks at that thread in long frames of 2025-12-25, 240 of 680 in there stood in the wait for jobs at `0x9D783E`, 56 in `0x9DA431` and 58 in `0x9D863F`. The rest was the handing out of the passes, which has stamps of its own.
- So most likely one long job of the world's update is what all wait for. More threads do not help with that, and starting it sooner or cutting it would.

## Done when

- The recorder has stamps in `0x9D7780` and in the jobs behind that wait, and says which job ends last and how long it runs.
- It is cut or started sooner, or closed with the numbers.
