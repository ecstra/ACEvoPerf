---
name: DEC-004-no-frame-warp-until-its-runtime-can-ship
kind: decision
description: Reflex 2 Frame Warp waits until NVIDIA ships a runtime the mod may redistribute
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
date: 2026-12-13
area: render
status: standing
---

## Decision

Reflex 2 Frame Warp is not built until its runtime is something the mod can ship. As of 2026-12-13 NVIDIA has published no Frame Warp SDK or runtime. Its DLL, `nvngx_latewarp.dll`, ships only inside THE FINALS with no licence to pass it on, so players would have to install another game to get it.

The owner's rule is to build it only if the DLLs can ship with the mod, the way the C++ mod shipped Microsoft's DirectStorage runtime under its licence.

## Alternatives

- Building it against a DLL the player takes from THE FINALS: works for the few who would do that, and is a hassle for everyone else.
- Waiting for NVIDIA's SDK: chosen, and checked again when NVIDIA publishes it.

## Consequences

- The game's own Reflex, Off, On and On+Boost, stays the latency feature.
- MIT licensed notes on calling Frame Warp directly exist (the reflex2-warp-lab repository), so the work starts from those once the runtime can ship.
