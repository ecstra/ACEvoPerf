---
name: TODO-013-faster-session-loads
kind: todo
description: cut the session load, 17 s on the Nurburgring with three quarters of it in one streaming phase that issues tens of thousands of 30 KB requests at a fifth of the drive's speed, by reading ahead in the proxy and serving those requests from memory
updated: 2026-12-04
links: [docs/systems/directstorage-streaming.md, docs/ops/telemetry.md, docs/research/one-percent-low-hunt-2026-09-05.md, docs/systems/content-package.md, bugs/BUG-019-car-physics-rebuilds-every-tyre-model-five-times.md, docs/research/memory-creep-2026-09-14.md]
status: open
by: owner
area: streaming
born: 2026-09-06
done:
author: ecstra
editor: ecstra
---

## What

Owner wording, 2026-09-06.

- "Faster Session: 100% we can do this."

## Where it stands

The game's own loading profiler (the `[LoadingProfiler]` lines of its log) on the release
session of 2026-09-06 13:11, where the Nürburgring 24h practice loaded in 15.05 s. The critical path
was the online handshake (0.9 s), the physics scene (1.6 s), the world initialisation on the
game thread (1.9 s) and then track resources streaming, 10.8 s for 1528 meshes, 1237 textures
and 439 instance sets, with the player car's physics (5.9 s) and graphics (2.0 s) loading in
parallel and finishing last. During the streaming stretch the mod's timeline shows the
FileToMemory queue averaging 260 MB/s with one second peaks of 900 MB/s, on a Samsung PM991a
NVMe good for about 3 GB/s, and the process CPU at 40 to 80 percent across 16 logical
processors while the game had boosted its loading pool from 2 to 11 workers. So the load is
neither disk bound nor idle. The request and processing pattern is the limit.

Every file the load pulls to memory is XOR ciphered in the package (the `.texturemips` tiles
are plain), so the game deciphers about 4 GB per session load on the CPU. The decipher loop
was not found yet, the key is stored as a qword in a package reader object.

## Measured again on 0.9.1, 2026-09-11

The owner's session of 2026-09-11 loaded the Nurburgring three times. The shape has not moved
and the numbers are a little worse than the 0.9.0 figures above.

| load | total | track resources streaming | share |
|---|---|---|---|
| 19:48 | 16.92 s | 12.61 s | 74.5% |
| 19:55 | 17.00 s | 12.64 s | 74.4% |
| 20:29 | 17.68 s | 13.14 s | 74.3% |

Everything else is small and fixed, namely the online handshake 0.72 s, the physics scene 1.6 s, the
world initialisation 1.9 s, committing meshes 1.6 s. Three quarters of a session load is one
phase, `Track resources streaming`, and that phase is the whole target.

**That last sentence is wrong, corrected 2026-09-12.** Streaming is three quarters of the elapsed
time and it is not the tail. In `logs/loadsampler-20260912-1055` the Nürburgring streaming phase
runs 10:56:15.132 to 10:56:27.541, while the load does not finish until 10:56:29.595. The last
2.05 s is a serial chain nothing else is waiting on, made of the dynamic track preset parse, then car
physics, then car graphics, each gated on the one before it. Car graphics starts 0.16 s after car
physics ends and 0.27 s before streaming ends, so it waits on physics and not on streaming.

The same shape holds in all seven loads of that session. The scene total equals the car start plus
the car total, to the millisecond. So there are two targets, not one, and the smaller one is the
cheaper, since about 2.05 s sits in a chain that no streaming work would have to get faster to release.
See [BUG-019](../bugs/BUG-019-car-physics-rebuilds-every-tyre-model-five-times.md) and the
dynamic track preset in
[optimisation-deepdive-2026-09-12](../docs/research/optimisation-deepdive-2026-09-12.md).

The mod's own queue statistics during that phase name the limit. Over the ten seconds of the
19:48 load.

| queue | requests | volume | rate | average request |
|---|---|---|---|---|
| FileToMemory | 8972 | 2.7 GB | 269 MB/s | 30 KB |
| GpuUpload Memory | 25885 | 1.5 GB | 147 MB/s | 5.8 KB |
| GpuUpload File (tiles) | 1001 | 0.5 GB | 52 MB/s | 53 KB |

About 470 MB/s in total from a Samsung PM991a that does around 3 GB/s, with the CPU at 40 to
80 percent and nothing saturated. The game issues tens of thousands of requests averaging
30 KB and 5.8 KB, so the cost is per request, not per byte. That is why the disk looks idle
and the load still takes 13 seconds.

This supersedes step 1 below. The sampler build is no longer needed to find where the time
goes, the queue statistics already say it.

## Readahead was built on 2026-09-12 and thrown away

The plan was to read the package in big blocks on a worker thread and answer the game's small
requests from that memory. It was written, it compiled clean, and it was deleted the same hour
for two independent reasons. Neither is worth rediscovering.

**DirectStorage will not accept it.** A queue is created with a source type and, in the words
of the header, it is "the source type of requests that this DirectStorage queue can accept".
The two queues that reach the drive are both created with `DSTORAGE_REQUEST_SOURCE_FILE`.

```
CreateQueue name='FileToMemory Queue'    source=FILE
CreateQueue name='GpuUpload File Queue'  source=FILE
CreateQueue name='GpuUpload Memory Queue' source=MEMORY
```

So a request on either of them cannot be rewritten to a memory source. The one queue that
takes memory sources is already fed from the game's own memory and never touches the drive.
Serving cached bytes into the loading path is not available through this API.

**The ceiling was about a second anyway.** The load moves roughly 3.3 GB. At the drive's
3 GB/s that is 1.1 seconds of reading inside a phase that takes 12.6. Per resource the
arithmetic is worse for the idea, since 3204 resources across 11 workers is 291 each, so a worker
spends about 43 ms on every resource it handles, where its share of the reading is under a
millisecond. Even a cache that answered every request instantly could not have reached the
third this todo asks for.

The page cache variant, reading the package into the Windows cache so the game's own reads hit
memory, needs `disable_bypass_io=1` to have any effect at all, because BypassIO skips the file
system cache. It trades away the fast path to maybe recover part of one second. Not worth it
without evidence that the reads matter, and the numbers above say they do not.

## What the sampler found, 2026-09-12

The load sampler ran for a 26 minute session on 0.9.1, which was a night Nurburgring single player,
a Red Bull Ring hotlap, and an online Touristenfahrten server, seven scene loads in all. It
samples two dozen threads round robin, a thousand times a second. The sampler of that day chose
them by the CPU time each had used since it was created rather than in the last two seconds, so
after its first refresh it held long lived threads whether they were busy or parked, and busy
workers came and went. A thread's shares are sound for the stretches it was held. The pick was
fixed on 2026-09-29, and nothing below has been measured on the fixed sampler yet.

The biggest single hotspot in game code during a load is a spin lock, and it belongs to the
engine's fiber job queue. The hot address is the `pause` inside a bare test and set loop.

```
0x279fac4: pause
0x279fac6: mov ecx, eax
0x279fac8: xchg dword ptr [rbx], ecx
0x279faca: test ecx, ecx
0x279facc: jne 0x279fac4
```

The function is `0x279fa90`, called from two places, `0x279f260` and `0x27a0fc0`, which are
the paths that log "Ran out of fibers" and "Ran out of jobs" next to the string
"JobQueue Fiber". So it is the job scheduler's own lock.

It is load specific, and not by a little. Its share of all samples, per fifteen second window.

| window | what was loading | spin share |
|---|---|---|
| t+30 and t+45 | Nurburgring, 16.7 s | 2.2% and 5.8% |
| t+630 | Red Bull Ring, 7.9 s | 3.1% |
| t+1260 | Touristenfahrten online, 17.9 s | 6.1% |
| five windows | the menu scene, 2.7 to 5.7 s | 0.2 to 0.9% |
| the other 93 windows | menus and driving | 0.3% or less |

Every spike is a track load and nothing else in a hundred windows comes near. Game code in
general goes from 5 to 10 percent of samples at rest to 15.7 and 17.8 percent during the two
long loads.

No engine flag reaches the job system. The flag table has `minimumcores` (shrinks every pool,
measured harmful) and nothing else about jobs, fibers, workers or concurrency.

## The per thread answer, 2026-09-12

A second run, one Nurburgring load (16.66 s total, 12.87 s streaming), with the sampler
reporting each thread against its own samples. What a resource worker does during the
streaming phase.

| thread | game code | job queue spin | blocked in a lock |
|---|---|---|---|
| Resource Manager Worker 3 | 42.3% | 26.9% | 45.1% |
| Resource Manager Worker 6 | 52.3% | 19.1% | 33.2% |
| Resource Manager Worker 7 | 51.4% | 18.8% | 35.1% |
| Resource Manager Worker 1 | 15.5% | 11.5% | 79.2% |
| Resource Manager Worker 0 | 15.9% | 9.9% | 77.4% |

The same threads thirty seconds later, sitting in the pits.

| thread | game code | job queue spin | blocked in a lock |
|---|---|---|---|
| Resource Manager Worker 0 | 1.7% | 0.8% | 97.8% |
| Resource Manager Worker 1 | 1.9% | 0.6% | 97.3% |

The streaming rows come from two windows and the old pick. Workers 0 and 1 were held through the whole of
a window that opens seven seconds before the load starts, so their rows mix the menu with the
load, and workers 3, 6 and 7 were held for only part of theirs. The job lock run with the fix off,
further down, held all eleven workers through its load window, and there workers 0 and 1 look like the rest, spinning
21.3 and 22.9 percent against 23.1 to 28.6 for the others. The workers do not split into busy ones
and ones waiting their turn.

So at rest a worker is parked and spins 0.8 percent of the time, and in that load window it spins
21 to 29 percent of the time. That is the answer. **About a quarter of a busy resource
worker's time during a session load is burned in a spin loop that makes no progress**, and most
of the rest of it is blocked. The sampler counts the spin as game code, so the game code figures
here include it, and the engine's real work outside the spin is 17 to 26 percent of a worker's
time.

The lock is badly built, which is why eleven workers on it hurt so much. The loop re-issues
`xchg` on every iteration rather than reading until the lock looks free, so every spinner takes
the cache line exclusively and slows down the very thread holding the lock.

```
0x279fac4: pause
0x279fac6: mov ecx, eax
0x279fac8: xchg dword ptr [rbx], ecx   <- a locked write, every iteration
0x279faca: test ecx, ecx
0x279facc: jne 0x279fac4
```

## Why the mod stops here

There is nothing proportionate left to do.

- No flag reaches the job system, the fiber count, or the worker count.
- Fixing the spin loop means patching game code. The loop is ten bytes and a read first
  version does not fit in ten bytes, so it needs an inline detour and a trampoline, which is
  machinery this mod does not have and has never needed. It would sit on an address that moves
  with every game build, in the scheduler every thread in the process goes through, and a
  mistake there is a deadlock for everyone who installs it. Against maybe two seconds of a
  seventeen second load.
- The engine's own `Loading thread boost` already takes the loading pool from 2 to 11 workers,
  which is what puts eleven threads on one bad spin lock in the first place. Reducing that is
  not reachable either.

The recommendation is to drop this todo the way BUG-012 and BUG-014 were closed, as the engine's own
cost on every card, with the cause named precisely enough to be worth telling Kunos. The
finding stands on its own. A session load is not disk bound, it is bound by the fiber job
queue's lock.

**Hold that recommendation, 2026-09-12.** Everything above is about the streaming phase and
stays true. It is not the whole load. The 2.05 s serial tail described at the top of this file
is a second target that owes nothing to the job queue lock, needs no game code patching, and
has two named contributors between them worth more than the tail is long. This todo stays open
until that tail is either taken or measured to be unreachable.

Not the decipher either. The 4 GB of XOR per load was the other suspect and it does not fit.
It is memory bandwidth work spread over eleven workers, and the CPU never saturates.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The sampler build is back on, and it is the only honest next step. Bring the sampler from commit `a119e8c` back for the Resource Manager Workers, sample one Nurburgring load, and name what those 43 ms per resource are. The queue statistics ruled the drive out, they say nothing about what the workers do with the bytes once they have them. | | owner | pending |
| 2 | Only then decide whether the mod has a lever at all. The honest prior after the numbers above is that it may not, and that this closes the way BUG-012 and BUG-014 did, as the engine's own cost on every card. | | owner | pending |

## The spin loop was patched and it made things worse, 2026-09-12

The lever above was built and measured rather than left as an opinion. The mod can rewrite those
ten bytes with an ini switch, a byte pattern scan, a detour into a page of our own holding the normal
shape of the loop, read the lock until it looks free and only then try the exchange. It applies
from `DllMain` while the process is single threaded, and mutual exclusion was verified by running
the replacement as a real lock under contention from 2, 4, 11 and 16 threads. All three matching
sites patched cleanly in the game, no errors, the session ran normally.

Two Nürburgring loads back to back on the same build, the only difference being the switch.

| | fix off | fix on |
|---|---|---|
| jobspin, mean of the workers in the load window | 24.9% | **29.6%** |
| load, the game's own profiler | 15.69 s | 16.10 s |
| blocked in a real lock | 40.3% | 34.9% |

The patch worked exactly as designed, and the design was wrong. `rva 0x0279FAC0` was the single
hottest bucket in the run with the fix off, 8.3% of the samples in its load window, and with the
fix on it leaves the exe entirely. Time in the wait loop then went **up** by 4.7 points, which on
roughly 4800 samples is about five sigma, so it is a real difference and not run to run noise. The
load time moved 0.4 s the wrong way, which is inside the spread already seen today (15.69, 16.10
and 16.66 s for the same track).

Why reading first loses here. With the bare exchange a waiter grabs the lock the instant it is
free, one round trip. Reading first costs two, a read to notice the release and then the exchange,
and with eleven threads reading they all notice at once, all eleven exchange, ten fail and go back
to reading. The textbook win only appears when the holder is slowed down by the waiters' traffic
more than the handoff is slowed by the extra round trip, and here the lock is handed off
constantly, so the handoff dominates. The engine's ugly loop is the right strategy for its own
contention pattern.

So the conclusion changes from "no proportionate lever" to something stronger and measured. **The
wait loop is a symptom, not the cause.** Eleven workers serialise on one job queue whose critical
section makes virtual calls, and how they wait only moves that time between "spinning" and
"blocked", it does not reduce it. A twenty one byte patch cannot fix a queue design.

Evidence in `logs/joblock-A-off-1446` and `logs/joblock-B-on-1450`.

## What the BUG-016 deep dive adds, 2026-09-14

From [memory-creep-2026-09-14](../docs/research/memory-creep-2026-09-14.md).

- **A menu load carries the previous track's teardown.** The same menu loads in a median 4.53 s after
  a Nürburgring GP (7 loads) against 2.59 s after a Red Bull Ring (4), with 1.46 s against 0.20 s of
  teardown inside it. Identical loads after identical predecessors drift a median 4 to 7 percent with
  no link to how much memory the session has grown.
- **The tyre builds are not the serial tail's cost.** BUG-019 is corrected, each build takes about
  0.15 ms and the 5.6 s of gaps sit around the compound asset fetch at `0x105fd00`, still unread.

## Done when

The Nürburgring session load, measured by the game's own loading profiler line, drops by a
third or more with the mod installed, and the cause of the remaining time is named.
