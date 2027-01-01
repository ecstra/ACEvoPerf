---
title: Cars thrown into the air on grass
summary: Several physics threads share one contact array in the terrain collision code, so a ray can receive the ground height calculated for another ray.
found: '2026-12-30'
version: 0.10.2
fixes: [grass-jump-fix]
code:
  - ['0x283B760', 'Collision test against the terrain']
  - ['0x283BBA1', 'Shared contact array, offset 0x98 of the heightfield data']
references:
  - ['ODE, heightfield.h, line 76', 'https://github.com/thomasmarsh/ODE/blob/bcfb66cd5e18e32e27cfaae3651ead930bbcda13/ode/src/heightfield.h#L76', 'The contact array is a member of the heightfield data.']
  - ['ODE, heightfield.cpp, line 1221', 'https://github.com/thomasmarsh/ODE/blob/bcfb66cd5e18e32e27cfaae3651ead930bbcda13/ode/src/heightfield.cpp#L1221', 'The collision function uses this array without a lock. It is written on line 1492 and read in the loop that follows.']
  - ['Calling dCollide from multiple threads, ODE mailing list', 'https://groups.google.com/g/ode-users/c/-758yZyiQko', 'A developer of ODE explains that collision checks can run in parallel for separate spaces, but not for the same space.']
---

## Symptoms

On the grass beside the road, cars are thrown into the air or sink into the ground for a moment. Incorrect ground heights were also recorded under a car that was standing still.

In a recording with all ACEvoPerf fixes switched off, the ground height under a tyre was wrong by up to 0.4 m, each time for a single physics step of 3 ms. With an early version of ACEvoPerf that did not include this fix, errors of up to 8.7 m were recorded. The two recordings were made in different places and are not directly comparable.

## Root cause

Each tyre casts three rays against the ground. For terrain, the game uses the heightfield of the Open Dynamics Engine (ODE). The collision code tests a ray against the plane of a terrain triangle, writes the contacts to an array, and then reads them back from it. This array is a member of the heightfield data and is shared by all threads without synchronisation. The public source code of ODE has the same structure [\[1\]](#reference-1), [\[2\]](#reference-2). In ODE, collision checks can run in parallel for separate spaces, but not for the same space [\[3\]](#reference-3).

The game runs this code on several threads, and 10 different threads were counted in one drive. When two threads test the terrain at the same time, one can overwrite the contacts of the other before they are read. This has not been observed directly in the running game.

To verify that this can happen, the game's collision code was run in a standalone test program on generated terrain, and each result was compared with the expected height.

| Threads | Rays | Wrong height | No contact found |
|---|---|---|---|
| 1 | 11 million | 0 | 0 |
| 4 | 34 million | 399,337 | 265,166 |

## Fix in ACEvoPerf

Each thread uses its own array. In a second run of the test with this change, all 41 million rays returned the correct height, and the time per ray did not increase.

## Suggested fix

Allocate the contact array on the stack or once per thread. It holds only 10 contacts.
