---
name: DEC-006-linux-through-proton-is-supported-from-0-5-untested
kind: decision
description: one DLL serves Windows and Proton, tells Wine apart at startup and never trusts the budget under it, stated as untested
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
date: 2026-12-13
area: platform
status: standing
---

## Decision

ACEvoPerf supports Linux through Steam's Proton from 0.5, stated as untested and likely to work, since the owner has no Linux machine. The owner set it on 2026-12-13, right out of the gate.

Proton loads a `dstorage.dll` from the game folder over its own with no launch option, which the C++ mod relied on from 0.3, so the same DLL serves both.

## Alternatives

- Windows only: leaves out the Proton players who ran the C++ mod.
- A separate Linux build, as 0.4 shipped after its budget rule broke under Proton: two builds to keep apart, where one that behaves well under Wine serves both.
- One DLL that knows when it runs under Wine: chosen.

## Consequences

- The mod tells Wine apart at startup by the `wine_get_version` export of `ntdll.dll` and names it, with its version, in the log.
- Nothing that reads the video memory budget trusts it under Wine, since DXVK reports the whole card as the budget with nothing held back for the desktop. That overfilled an RTX 3080 under the C++ mod's 0.4 budget rule. A feature sizing from the budget stands down or takes a safe figure there.
- Every Windows call a player feature makes is one Wine implements, and a feature whose call fails stands down with one log line, as on any mismatch. Wine's `IsHungAppWindow` waits for the window's answer for up to 5 s where Windows answers at once, which the tile wait fix only asks after 10 s of stopped frames. That is a reading of Wine's source, not a test.
- The readme says Linux through Proton is supported as untested, and the release notes say the same.
