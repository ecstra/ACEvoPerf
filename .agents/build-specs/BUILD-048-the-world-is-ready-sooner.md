---
name: BUILD-048-the-world-is-ready-sooner
kind: build-spec
description: the game's own thread waits 2.5 to 3 ms a frame before it hands out the passes, so a test build times every job of every helper thread first, and the one that ends last is made shorter or starts sooner
updated: 2026-12-26
links: [todos/TODO-035-what-the-game-s-thread-waits-for-before-the-passes.md, plans/free-roam-at-80-fps.md, docs/systems/the-game-s-threads.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/the-world-is-ready-sooner
born: 2026-12-26
done: 2026-12-26
---

## Goal

Before the game's own thread hands out the passes it stands 2.5 to 3 ms a frame in one step, `0x9D7780`, mostly waiting for jobs of the world's update. It is the longest thing left on that thread. After this it is known which job ends last and why, and that job is shorter or starts sooner. The owner on 2026-12-26 at 15:19, "Merge and start".

## Behaviour

**The recorder of jobs**, test builds alone.

- Every job of the game's three groups of threads goes through one call, at `0x2A9444C`. A hook there notes the job's function, the thread it began and ended on and both times.
- `acevo_jobs.csv` has every fourth frame whole, each step of the game's own thread and each job of 0.02 ms or more with its start in the frame, its length and its thread.
- The calls inside `0x9D7780` and the two long functions behind it get time stamps too, as the rest of the frame has.
- The job of the ground, `0x9E37F0`, gets stamps of its own in front of 183 of its calls. `acevo_ground_steps.csv` has a row for each time it ran.
- The two recorders that work on every draw and every thing, `passes` and `places`, are left out of a test build unless `acevo_leave_out.txt` asks for them, since they slow the threads a test is to measure.

**Old ground goes aside**, crate `acevo-old-ground`, in every build.

- When the ground's job drops a piece of ground, the file it was loaded from, a plain block of memory, is given back by a thread of the mod's own. The job goes on at once and so does the frame that waits for it.
- Everything else of the piece, what belongs to the card among it, the game still deletes itself, where and when it always did.
- Where more than 64 wait for the thread, the job gives the block back itself as the game does.
- The log says once that old ground is given back beside the frame, or why not. The summary says how many pieces went, the longest and how many the job kept.

## Edge cases

- A job that waits and goes on on another thread. Its row has both threads.
- A job that runs others while it waits. The others lie within its time.
- More jobs than there is room for between two frames, 8,192. The row says that some are missing.
- A build of the game whose bytes differ. The recorder and the fix stand down with one line each.
- Player builds have none of the recorder.
- Something else of the game's still holds the file, such as a load that is under way. The mod only lets go of the piece's share, and whoever lets go last gives the block back, as always.
- A piece with no file, or one that never finished loading. There is nothing to hand over.
- A panic in the mod's part. The block is given back right there.
- An AMD, Intel or NVIDIA card, any memory and any resolution, and Proton. Nothing here is the card's, and the fix is a thread and a plain free.

## Out of scope

- The jobs of the passes, which more threads share since BUILD-047.

## Decisions

**Is this the best method?** For the recorder, yes. Looks at the threads from outside, `logs/tools/spin.py`, name a function but not the job it belongs to or when it ran, and the call stacks of long frames say nothing about a usual one. One hook at the one place all jobs go through covers them all. Its weakest point is its own cost, two readings of the clock and some 60 ns a job.

**And for old ground?** Yes, by what was read and measured on 2026-12-26.

- **The cause.** A piece holds the file it came from, a `FileBuffer`, through a shared count at `+0xA0`. The first thing its deleting at `0xC82FB0` does is let go of it, and in 6 of 7 recorded moments the job stood right there in Windows' giving back of the memory. The seventh stood in a texture's own small parts, which stay with the game.
- **How long it takes.** 72 MB, a square's heights by their tiles, go back in 3 ms in a quiet process and in up to 17 in one as busy as the game, with ten threads at work and three that load, a test in the scratchpad, `bigfree`. The game showed 7 to 24.
- **Not in small pieces.** Taking the pages out bit by bit before the free took 35 to 160 ms and held other threads up more than one free does, 14 to 25 ms at worst against 1 to 2.
- **Not kept for the next piece.** A block kept back would save the free and the filling both, but it holds that memory for good, and the loading that would take it is code of the game's in another place.
- **Not the whole piece.** The textures in it belong to the renderer, whose lists are the drawing threads' own.
- **The weakest point** is that Windows locks the process's list of memory as it takes a block back, so another thread that asks for memory in that moment waits. In the test others waited no longer than without it. The drive has to show it, by the ground's job and the long frames.

## Changes

2026-12-26, the owner's drive of 15:37 to 15:43 with 4bef4a7, `logs/jobs-1-20261226`, 71.8 fps over 18,671 frames, and 69.2 with a 1 percent low of 53.1 in plain driving alone.

- **The wait is for the ground's job**, in 4,796 of 5,125 frames, but it is 0.91 ms a frame and not 2.5 to 3. The rest of `0x9D7780` is the thread's own work, 0.42 behind `0xBE0F50`, 0.37 behind `0x9DA42C`, 0.23 behind `0x9D8C42` and 0.21 behind `0x9D8F00`. The job itself runs for 1.7 ms, 0.68 of it in the culling's dispatch behind `0xCA1442` and 0.33 in the loop over tiles behind `0xC9EDE9`.
- **The card is the limit again.** The thread works 11.4 ms a frame and the card 13.8, `logs/tools/limits.py` and `whatif.py`. The ground's wait gone alone is 71.8 to 72.2 fps by that sum, below the owner's bar. The card 1.5 ms shorter is 77.6, both together 79.3, and 1.5 less on the thread with 2.0 less on the card 83.0.
- **Six stutters of 26 to 42 ms in 214 s of plain driving are the ground's job.** It takes 7 to 24 ms behind `0xCA1CF6`, where it drops a square of ground that is no longer near, and the thread stands and waits. In 6 of 13 looks at that job in long frames of the day before it was giving memory back to Windows there, `0xC82FB0` at `0xCA1D1F`, `ZwFreeVirtualMemory`.
- A seventh, 41 ms, stood in `0x9D4CA3` and the job in `0xCA1442` for the same 28.7 ms, so both waited for a third. Not explained.
- The long frames at 15:42:56 are the pause, and those at 15:40 the camera's changes, BUG-040.
- The two old recorders cost the thread 0.2 ms a frame, held against the drive before at 94 places. So they are a part of what BUG-038 could not explain, and not all of it.
- So the mending is for the stutters first. The wait of each frame goes with savings on the card, plan step 15.

2026-12-26, the owner's drive of 16:12:40 to 16:17:55 with 2388be7, `logs/oldground-1-20261226`, up to 295 km/h, no crash. It took no turns, since a square goes too seldom for that.

- **Dropping a square takes 0.12 to 0.30 ms, five times out of five.** It was 7.3 to 23.9 in six out of six the drive before, `logs/tools/hitches.py`. No long frame stands there any more, and the ground's job was over 10 ms once in 21,367 and not four times in 7,488.
- The thread gave 88 files back over the session, the longest in 3.5 ms, so nothing else was held up for longer. None had to go within a frame.
- Two long frames of driving are left, 49 ms at 16:13:26 in `0x1FBBABC` for 32.7 and 47 ms at 16:14:11 in the ground's job at `0xCA2FC6` for 33.6. No texture was being placed at either. With the 28.7 of 15:41:26, before the fix, that makes three of about two turns of Windows' clock for a thread, 31.2 ms. So one idea is that Windows took the processor from a thread the others wait for. Not checked.
- 67.8 fps, the card 14.6 ms a frame and the thread 11.2. The last two minutes ran 62 fps with the card alone the limit.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The recorder of jobs and the stamps, with tests | | agent | done |
| 2 | The two old recorders rest unless asked for | | agent | done |
| 3 | A drive that says which job ends last | | agent | done |
| 4 | The mending | | agent | done |
| 5 | The owner's drive with the mending in turns | | agent | done |

## Proof

- The recorder's code is tested against stand ins for the game's job and its thread.
- The drive's `acevo_jobs.csv` shows the wait at `0x9D7839` ending as the last job ends.
