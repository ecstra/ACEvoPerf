---
name: DEC-002-dstorage-dll-stays-the-entry-point
kind: decision
description: the mod keeps loading as dstorage.dll, with the entry in one crate the rest of the mod never depends on
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
date: 2026-12-13
area: foundation
status: standing
---

## Decision

The mod keeps loading as the game's `dstorage.dll`. The exe imports it directly, so it maps before the game's own code runs and before the game starts NVIDIA's Streamline. Every streamed file passes through it, which is where the loading and free roam work happens, and it works under Proton as it is.

The code that makes the mod a `dstorage.dll` lives in one small entry crate. The rest of the mod never depends on how it got loaded, and DirectStorage handling is one feature crate like any other. The C++ mod grew everything inside its DirectStorage code, and this keeps that from happening again.

## Alternatives

- `version.dll`, `winmm.dll` or `dinput8.dll`, which the exe also imports: installing and removing would touch no game file, but OptiScaler, ReShade, ASI loaders and the DLSS unlockers use those names, and Wine has its own built in copies, so Linux players would need a launch option.
- `dxgi.dll`: the same name clashes, and NVIDIA's Streamline already sits in the DXGI path.

## Consequences

- Uninstalling needs a Steam file check, and a game update that ships a new `dstorage.dll` removes the mod.
- Moving to another entry later means writing a new entry crate and nothing else.
