---
name: BUILD-004-exception-diagnostics
kind: build-spec
description: a development build logs every exception in the game's process with its type, thread and throw site, to name what leaves the scheduler's lock taken
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
status: closed
branch: feat/exception-diagnostics
born: 2026-12-13
done: 2026-12-13
---

## Goal

A development build logs every exception raised in the game's process, with its type, its thread and the code that threw it, so the next hang after free roam names what left the task scheduler's lock taken (BUG-001).

## Behaviour

- In a development build the mod's setup installs one vectored exception handler, first in the chain. It records each exception and passes it on untouched, so the game, its crash logger and every other handler behave as before.
- The handler copies the exception code, the thread id, the exception's parameters and up to 24 return addresses into a fixed ring of 256 slots. It allocates nothing, takes no lock and writes no file.
- A thread of its own drains the ring every 250 ms, so the exceptions are logged even where the memory sampler could not start, and writes one line per exception to `acevo_perf.log`, with the time, the code, the type name read from the throw information for a C++ exception, the thread's name and the return addresses as module and RVA.
- The debugger notices Windows raises for thread names and debug output, codes `0x406D1388`, `0x40010006` and `0x4001000A`, are skipped.

## Edge cases

- More than 256 exceptions between two drains. The oldest are overwritten, and the log says how many were lost.
- Throw information that points at memory that cannot be read, or outside any module. The type is logged as unknown. Every read of the game's memory goes through `ReadProcessMemory` on the mod's own process, which fails instead of faulting.
- A panic in the handler never unwinds into the game, and the exception is passed on as if the handler were not there.
- A player build installs no handler.

## Out of scope

- Fixing the hang, which follows once the log names the cause.
- Symbol names beyond module and RVA.

## Decisions

- DEC-003: diagnostics in their own crate, left out of player builds.
- The handler, the ring and the reads of the game's memory live in `acevo-hook`, since they call into Windows. The line format and the decoding of the throw information are plain functions in `acevo-diag`, tested on memory built in the test.
- Only the `windows-sys` features the handler needs are added, and no new crate.

## Proof

- `brain gates` green.
- Unit tests for the skip list, the line format, the ring's overwrite and lost count, and the decoding of a C++ type name from throw information.
- The owner's launch. The log shows the two C++ exceptions NVIDIA's camera overlay raises at every startup, which proves the handler sees real exceptions. Then free roam and a quit, again until the hang comes back, with the log read for what came before it.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Tests for the skip list, the format, the ring and the decoding, failing first | | agent | done |
| 2 | The handler and the ring in acevo-hook | | agent | done |
| 3 | The draining and the lines in acevo-diag | | agent | done |
| 4 | The gates green | | agent | done |
| 5 | The owner's launch, until the hang comes back | | agent | done |

