---
name: BUG-041-once-in-some-minutes-of-driving-a-frame-waits-thirty-milliseconds-for-nobody-known
kind: bug
description: three single frames of 41 to 49 ms in seven minutes of driving on 2026-12-26 stood for 28.7 to 33.6 ms in three different places, with nothing loading beside them, and what they waited for is not known
updated: 2026-12-26
links: [build-specs/BUILD-048-the-world-is-ready-sooner.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: performance
reported: 2026-12-26
---

## Problem

In plain driving single frames of 41 to 49 ms come once in two to four minutes. They are what is left of the stutters of BUG-034 after BUILD-039 to BUILD-048.

## Evidence

- `logs/jobs-1-20261226`, 15:41:26.26. The game's own thread stood in `0x9D4CA3` and the ground's job in `0xCA1442`, both for 28.7 ms at the same time.
- `logs/oldground-1-20261226`, 16:13:26.26, the thread in `0x1FBBABC` for 32.7 ms, and 16:14:11.72, the ground's job at `0xCA2FC6` for 33.6 ms.
- No texture was being placed at any of the three, and the game's log is silent.
- `logs/mirrors-1-20261226`, 16:54:32.45, a frame of 45 ms, the only one over 33 ms in 218 s. The thread stood in `0x9D4CA3` for 29.6 ms and the ground's job in `0xCA1442` for 30.1 ms, the same two places as in the first.
- `logs/mirrors-2-20261226`, 17:22:20.53, a frame of 47 ms, the thread in `0x9D4CA3` for 35.0 ms and the ground's job in `0xCA1442` for 35.0 ms. So three of five are these two places together, and `0xCA1442` is where to read first.

## Cause

Not known. One idea is Windows itself. A thread it takes the processor from comes back after two turns of its clock, 31.2 ms, and all three are near that. The game's queue of jobs has a lock that others wait for without a rest, so one thread without a processor could hold up all. The test build does not write down yet which thread runs where.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Have the test build write down which thread lost its processor in a long frame | | agent | pending |

