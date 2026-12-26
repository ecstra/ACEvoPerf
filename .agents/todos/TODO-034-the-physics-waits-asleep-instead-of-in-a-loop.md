---
name: TODO-034-the-physics-waits-asleep-instead-of-in-a-loop
kind: todo
description: in a drive the physics' thread takes 99 percent of a core, since it asks for the time without a rest until its next step is due, which heats the laptop and holds the card's clock down
updated: 2026-12-26
links: [docs/systems/physics-and-the-frame.md, todos/TODO-031-what-the-processor-does-while-it-waits-and-the-heat-it-makes-for-the-card.md]
author: ecstra
editor: ecstra
status: done
by: agent
area: performance
born: 2026-12-26
done: 2026-12-26
---

## What

- The physics' thread takes 99 percent of a core in the drive of 2026-12-26 at 13:07 and none in a replay, `logs/small-1-20261226/threads.csv`.
- Its loop, `0x158F5A0` to `0x158F933` in the 0.10.2 exe, reads the clock and goes round again at once while the end of its last step lies ahead. It never sleeps but in a pause. A step takes some 0.8 of every 3 ms, so some 70 percent of that core does nothing.
- On a laptop the processor and the card share cooler and power. The card ran at 1,605 MHz of 1,747 in the last replay, held by heat in 98 of 100 looks.

## How

Where the step is not due yet the thread sleeps on a fine timer of Windows until shortly before it is, and only the last bit is spent in the loop. A step must not come later than it does today, since the wheel's force and the car's place hang on it.

Its weakest point is a sleep that ends late. So the steps' times are recorded with and without, and it stands down where they get worse. Under Proton the fine timer has to be there too, or it stands down.

## Done when

- The steps come as evenly as before, and the thread takes a third of a core or less.
- The card's clock and the frame rate of a drive are known with and without.
