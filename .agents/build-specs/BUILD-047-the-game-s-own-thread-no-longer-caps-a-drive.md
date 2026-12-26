---
name: BUILD-047-the-game-s-own-thread-no-longer-caps-a-drive
kind: build-spec
description: more threads share the drawing, the physics sleeps while it waits, and a test build times every step of the game's thread in every frame, so a slow drive explains itself
updated: 2026-12-26
links: [plans/free-roam-at-80-fps.md, bugs/BUG-038-the-card-waits-longer-for-the-processor-in-a-drive-than-it-did-a-day-ago.md, todos/TODO-033-more-of-the-game-s-own-threads-draw.md, todos/TODO-034-the-physics-waits-asleep-instead-of-in-a-loop.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/the-card-waits-for-the-processor
born: 2026-12-26
done: 2026-12-26
---

## Goal

In a drive the game's own thread needs 13.8 to 15 ms for each frame and gives the card all of its work at the end, so free roam stops at some 70 fps. After this the drawing is shared by more threads, the physics no longer burns a core while it waits, and a test build writes down what each step of that thread took in every frame. The owner on 2026-12-26 at 14:13, "Go ahead. And add proper loogging so you can stop saying that you don't know?"

## Behaviour

**More threads that draw**, crate `acevo-draw-threads`.

- The group of threads that draws gets half of the logical processors and two more, 12 at most, where the game gives it fewer. So 6 of 8 where the game gives 2, 8 of 12 for 4, 10 of 16 for 5 and 12 from 20 on.
- The groups for physics and loading keep their numbers.
- While the game loads it lends its drawing threads to the loading, down to one. The mod leaves that alone and gives its number again once the game is back at its own.
- The log says once how many threads draw now and how many did, or why it stays as it was.

**The physics asleep**, crate `acevo-physics-rest`.

- Where the next step is not due yet, the physics' thread sleeps until shortly before it is, on Windows' fine timer, and only the last bit goes round in the game's loop.
- How early it wakes follows from how late the last sleeps ended, 0.2 ms at least and 1.5 at most.
- A step starts no later than it does today. Where more than 2 in 100 of the last 2,000 sleeps end after the step was due, it stands down for the launch with one line.
- The summary says how many steps there were, how much of the time it slept and how many started late.

**The recorder**, in `acevo-diag`, test builds alone.

- 268 calls take a time stamp first, those of the frame loop and of the seven functions behind it that do the most, all but the ones that call next to nothing themselves. So the time between two stamps belongs to the first of them, and all of a frame is covered.
- `acevo_steps.csv` has a row for each frame with its length, its wait at the top and every step of 0.03 ms or more by its place in the exe.
- `acevo_threads.csv` has once a second how much of a core each of the game's threads took.
- The summary names the twelve longest steps with their mean and their longest.
- `logs/tools/why.py <session> <session>` holds two drives against each other at the same places and says which steps, threads, clocks or programs beside the game make the difference.

**Keys of a test build.** Ctrl+Shift+F6 has the threads that draw take turns every 4 s, the game's own number against the mod's. Ctrl+Shift+F4 turns the sleep of the physics off and on.

## Edge cases

- Fewer than 8 logical processors. The number would be 5 or less for 6 and 4 for 4, and the main thread, the physics and the loading need room too. So below 8 the game's number stays.
- The game run with fewer processors than there are, `-simulatedcores` or a mask. The number of the mask counts.
- A graphics change that builds the renderer anew, with a new group. The group is asked for in each frame, so the new one gets the mod's number too.
- A number the game picks that is as large as the mod's or larger. It stays.
- The fine timer is not there, on an old Windows or under Wine. The physics waits as the game has it, with one line.
- A pause, a replay and the end of the game. In a pause the game sleeps by itself, in a replay it makes no steps, and at the end it sets a byte the sleep looks at first, so no sleep is longer than 5 ms.
- The physics at another speed, `+0x198` in its controller. The due time holds it already.
- An AMD, Intel or NVIDIA card, any memory and any resolution. Nothing here is the card's.
- A build of the game whose bytes differ. All of it stands down.
- The recorder's ring is full, 8,192 stamps in a frame. The frame's row says so and its rest is counted as one.

## Out of scope

- A finer cut of the update of the world, which the game's thread does alone. The recorder has to show first what it is worth.
- The check of hidden triangles made cheaper to record, BUG-038, which comes next.

## Decisions

- **Is this the best method?** The cause is read from the exe and measured. The card gets nothing before the thread is done, 14.1 of 15 ms, `logs/tools/timeline2.py`. Five threads draw and each is idle for 61 of 100 looks, and the cut into 4 pieces, `0x1FEE0BE`, leaves the longest piece at 0.64 ms whatever their number.
- Handing the card its work in two halves was weighed. It shortens the wait for a picture and not the thread's time, which is the limit.
- Changing the game's own rule at `0xEF5520` was weighed. It has run before the mod is loaded, 5 s earlier in the log. So the mod asks for the group where the frame loop does, `0x79EC20`, and starts it anew by the function the game uses for its loading, `0x2A94E50`.
- Taking the six idle threads of the physics was weighed. A race with many cars may need them, and an idle thread costs nothing.
- Giving the physics' thread a lower priority was weighed. It would still heat the laptop, and the wheel's force hangs on its steps.
- Windows' sampling of all threads with their calls was weighed for the recorder. It needs an administrator and a tool of its own for each drive. The stamps are there in every test build and cost some 30 ns each.
- **The weakest points.** All threads take their jobs from one queue behind one lock that spins, `0x2A94680`, so more threads may wait for each other. The turns settle it. And a sleep that ends late makes a step late, which the driver may feel in the wheel. The recorder counts each.

## Proof

- Tests of the number for each processor, of the plan of a sleep, and of the stamps put together to steps.
- Tests on functions of the mod's own for each hook, as the others have.
- One drive with turns for the threads, and the physics on and off in it.
- What only a player's machine can show is a processor with 8 or 12 threads, one of Intel's with slow cores, and Proton.
- `brain gates` green.

## Changes

- 2026-12-26, 14:47. **Passes are cut into 4 pieces as before.** The first draft cut them into 8, and the owner's launch of 14:44 ended after half a minute as the world loaded, `logs/crash-cut-1-20261226`. The game keeps a record for each pass with room for the counts of four pieces, and the sixth writes over the pass's name behind it. The spec had looked at the number of lists and not at that record. A finer cut would need the pieces from the fifth on to share a place, and it is only worth a look if the recorder shows the passes' own pieces as what the thread waits for.
- In that launch the physics' thread took 26 percent of a core and not 99, with 7 of 3,708 sleeps ending late.
- 2026-12-26, 15:05 to 15:13. **The owner's drive with 2d98995 went through**, `logs/threads-1-20261226`, no crash, threads started anew 48 times.
  - **More threads that draw win.** Over 44 turns the game's own thread needs 1.10 ms less, give or take 0.07, 13.60 to 12.49. The frame is 0.71 ms shorter, give or take 0.11, in 37 of 42 turns. That is 67.4 to 70.7 fps, the 1 percent low from 50 to 55 and the frames under 60 fps from 14 to 6 in 100. The two waits for jobs fell by 0.66 and 0.65 ms, `logs/tools/why.py`. The longest frame around a switch is 17.5 ms in the middle, so starting threads anew is not seen.
  - At the places shared with the drives of 2025-12-25 it is 0.93 ms faster than those, over only 16 seconds.
  - **The sleep of the physics** takes its thread from 99 to 32 percent of a core and all of the game from 492 to 449. The card ran at 1,625 MHz with it and 1,611 without, at 86.5 degrees in both and on other roads, so what it wins in frames is not shown.
  - **The steps stay in time.** With the sleep 2.1 in 100 steps came more than 3.5 ms after the last, without it 2.7, and none over 9 ms, `logs/tools/stepeven.py`. 230 of 100,517 sleeps ended late. With 10 threads that draw it is 10.8 in 100 against 6.4 with 5, in the turns through the city, and over 5 ms 1 in 8,000 in both.
  - **What holds the thread now.** Before the passes are handed out it waits 2.5 to 3 ms for the update of the world, in `0x9D7780` behind `0x8FD7D5`, mostly at `0x9D783E` for jobs. Then come the passes with 1.7 to 2.4 and the look for what shows with 0.6 to 1.2. In the drive's last part it waited 4 ms a frame for the card, so the card is the limit again on many roads.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec | | agent | done |
| 2 | The recorder and its tests | | agent | done |
| 3 | The threads that draw, tests first | | agent | done |
| 4 | The sleep of the physics, tests first | | agent | done |
| 5 | The keys, the docs and the gates green | | agent | done |
| 6 | The owner's drive | | agent | done |

