---
name: TODO-022-measure-what-the-test-version-s-recorders-cost-in-frame-rate
kind: todo
description: every drive so far was recorded with the development build, and nobody knows how many frames its recorders take from it
updated: 2026-12-24
links: [docs/ops/measuring.md]
author: ecstra
editor: ecstra
status: open
by: agent
area: tooling
born: 2026-12-24
---

## What

The owner on 2026-12-24 at 20:34, after a drive with the development build at 64 fps. "It never reached 80-90 like it usually does with the previous mod on". No recorded drive on that road reaches 80, with any version, so either the recorders cost much or the frame rate he remembers is from another place.

## Done when

The same replay runs once with the player build and once with the development build of the same code, both timed by the same outside tool, and the difference stands in `docs/ops/measuring.md`.
