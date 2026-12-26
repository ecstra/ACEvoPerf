---
name: BUILD-048-the-world-is-ready-sooner
kind: build-spec
description: the game's own thread waits 2.5 to 3 ms a frame before it hands out the passes, so a test build times every job of every helper thread first, and the one that ends last is made shorter or starts sooner
updated: 2026-12-26
links: [todos/TODO-035-what-the-game-s-thread-waits-for-before-the-passes.md, plans/free-roam-at-80-fps.md, docs/systems/the-game-s-threads.md]
author: ecstra
editor: ecstra
status: draft
branch: fix/the-world-is-ready-sooner
born: 2026-12-26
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

**The mending** is chosen once the recorder has spoken, under Decisions.

## Edge cases

- A job that waits and goes on on another thread. Its row has both threads.
- A job that runs others while it waits. The others lie within its time.
- More jobs than there is room for between two frames, 8,192. The row says that some are missing.
- A build of the game whose bytes differ. The recorder stands down with one line.
- Player builds have none of this.

## Out of scope

- The jobs of the passes, which more threads share since BUILD-047.

## Decisions

**Is this the best method?** For the recorder, yes. Looks at the threads from outside, `logs/tools/spin.py`, name a function but not the job it belongs to or when it ran, and the call stacks of long frames say nothing about a usual one. One hook at the one place all jobs go through covers them all. Its weakest point is its own cost, two readings of the clock and some 60 ns a job.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The recorder of jobs and the stamps, with tests | | agent | done |
| 2 | The two old recorders rest unless asked for | | agent | done |
| 3 | A drive that says which job ends last | | agent | pending |
| 4 | The mending | | agent | pending |
| 5 | The owner's drive with the mending in turns | | agent | pending |

## Proof

- The recorder's code is tested against stand ins for the game's job and its thread.
- The drive's `acevo_jobs.csv` shows the wait at `0x9D7839` ending as the last job ends.
