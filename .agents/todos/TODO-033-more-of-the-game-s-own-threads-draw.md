---
name: TODO-033-more-of-the-game-s-own-threads-draw
kind: todo
description: the game gives drawing 5 threads of 16 and each waits 61 percent of the time, while its main thread is busy for all of the frame and caps a drive at some 70 fps
updated: 2026-12-26
links: [plans/free-roam-at-80-fps.md, bugs/BUG-038-the-card-waits-longer-for-the-processor-in-a-drive-than-it-did-a-day-ago.md]
author: ecstra
editor: ecstra
status: done
by: agent
area: render
born: 2026-12-26
done: 2026-12-26
---

## What

In a drive the card gets a whole frame's work in one go, 14.1 ms behind the top of the frame, `logs/tools/timeline2.py`. The game's own thread needs that long to get everything ready, so a drive cannot pass some 70 fps however light the card's work is. The replay needs 11 ms, since it has no traffic, no physics and no mirrors.

**Where its time goes**, 8,490 looks in the drive of 2026-12-26 at 13:07, `logs/tools/prof.py` and `hotnames.py`, in ms a frame of 15.6.

| What | The game's thread | Each of 5 render workers |
|---|---|---|
| The driver and Direct3D | 3.6 | 1.4 |
| Recording, culling and the renderer | 3.3 | 1.9 |
| The mod | 0.3 | 0.35 |
| Waiting for jobs in a loop | 1.5 | 0 |
| All else of the game | 5.3 | 2.4 |
| Asleep | 1.6 | 9.5 |

**How the game splits the processor**, `0xEF5520` in the 0.10.2 exe. Drawing, physics and loading start with 2 threads each. For each logical processor from the ninth on, its number less 8 is taken modulo 5. At 0 and 2 physics gets one more, at 1 and 3 drawing, at 4 loading. So 8 give 2, 2 and 2, 12 give 4, 4 and 2, 16 give 5, 6 and 3 and 24 give 8, 9 and 5. None is tied to a processor, all masks are full. The three lists stand at `+0x48` for drawing, `+0x60` for physics and `+0x78` for loading, and `0x9CEAB0` adds an entry. The game itself moves threads between the groups as it loads, `0x7E64F0`, so a group can have another size.

The six physics workers took 1 percent of a core each in the drive. A race with many cars may need them, so they stay, and drawing gets more on top.

## What it may win

Not known before it is tried. The recorded passes alone take 10.7 ms over all threads in 29 pieces, 1.8 ms at best on six threads and 1.0 on eleven. The rest of the shared work is as large again. The main pass comes in 4 pieces whatever the number of threads, so it may have to be cut finer too.

## Done when

- A test build starts more threads for drawing and one drive with turns, or two drives by place, say what the game's thread needs then.
- It is built for every number of processors from 8 up, or closed with the numbers.
