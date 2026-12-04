---
name: BUG-014-ui-pages-lag-on-open-switch-and-interaction
kind: bug
description: the menu, the in session menu and the pause menu lag, the settings, controls and vehicle setup pages stall on open, on every switch and while they are used, split by the 2026-09-14 deep dive into BUG-024 to BUG-027, fixed by the responsive UI and owner verified, with what page opens still cost filed as BUG-028
updated: 2026-12-04
links: [docs/systems/responsive-ui.md, docs/research/responsive-ui-rounds-2026-09-15.md, docs/research/ui-lag-deepdive-2026-09-14.md, bugs/BUG-024-pit-menu-pages-update-the-ui-one-frame-in-three.md, bugs/BUG-025-controls-page-scans-the-page-once-per-new-row.md, bugs/BUG-026-vehicle-setup-asks-for-the-setup-twice-per-open.md, bugs/BUG-027-ui-stylesheets-are-read-and-parsed-again-on-every-page-load.md, bugs/BUG-028-page-opens-still-hold-frames-of-100-to-200-ms.md, todos/TODO-027-the-ui-developer-build-and-one-session.md, decisions/DEC-019-ui-lag-work-reopened.md, decisions/DEC-020-responsive-ui-is-one-switch-on-by-default.md, bugs/BUG-013-one-percent-lows-drop-after-window-or-input-switch.md, docs/research/ui-lag-hunt-2026-09-06.md, decisions/DEC-010-no-ui-changes-ship.md, todos/TODO-011-ui-overhaul-through-injected-scripts.md]
status: fixed
severity: bug
area: ui
reported: 2026-09-06
parent:
author: ecstra
editor: ecstra
---

## Problem

The owner wrote "So there is three UI surfaces. 1. The menu itself pre-map 2. The menu inside the
map, but before starting the lap 3. the pause menu during the lap. These are a bit laggy. And
even worse, the items within these menus. So settings page within any of these menus lags a lot
when opened. Same for controls page, it takes nearly a second to load (it loads, just very very
slowly and lagging the entire game and keeps the game at lagged fps while editing). And the
vehicle setup in the pre-lap menu also lags." Later the owner wrote "The issue is not after opening tho, its
during open and close and switching and interaction", "animations is like 10x slow and changing
the pages makes the game stutter and lag and interacting with anything makes it slow".

## Evidence

- Baseline of 2026-09-06 10:41 (race paused, 85 fps steady): every page switch is a full
  document reload costing one frame of 120 to 160 ms (pause, settings, back to the HUD). Opening
  the controls page stalls 800 to 1000 ms in the two seconds that follow. Switching a bindings
  group is the worst single frame, 260 to 360 ms, with 1.0 to 1.5 s of stall per switch. The
  vehicle setup page opens at 12 to 29 fps for a few seconds. Idle on any page the frame time is
  the game's own.
- The JavaScript of those pages is cheap in itself: the probe counted 10,000 callbacks a second
  on the controls page adding up to under a millisecond of script.
- Cohtml creates no threads. Its layout and style work (work type 1) is handed to the game
  through the `OnWorkAvailable` callback, the game posts a job per notification, and its render
  thread executes queued jobs while it waits, so the render thread ran the UI's layout itself,
  with 180 to 460 ms of every second on the heavy pages, single tasks up to 53 ms, CPU time equal to
  wall time. Moving that work to a thread of the mod changed nothing, the render thread waits for
  the layout result anyway.
- V8 flags (`--no-flush-bytecode --sparkplug`) changed nothing measurable.
- Idle, the controls page costs under 4 ms of layout a second. While the owner hovers or
  scrolls it costs 200 to 550 ms of layout a second, 5,000 to 11,000 forced layout reads a
  second (`getBoundingClientRect` and `getComputedStyle`, 1,400 idle), 250 to 600 new elements a
  second and 300 to 800 ms of script a second in anonymous frame callbacks, at 10 to 40 fps.
- The reads come from the per row visibility loops of the lazily loaded components. The game
  starts a loop on every connect and every restore of a row's body and ends none of them, so a
  scrolled list runs six to eleven loops per row (up to 121,000 loop callbacks a second), each
  forcing a layout read between the writes of the others.
- Two script corrections injected as a Cohtml initial script from the DLL, one loop per element
  and one visibility sweep per 125 ms with all reads before all writes, cut the loop callbacks
  to 10,000 and the forced reads to about 1,000 a second. Layout time, the transitions and what
  the owner felt did not change, since a relayout of the 1,200 element page costs tens of
  milliseconds by itself and the scripts trigger one on nearly every frame of a hover or a
  scroll (focus box moves, scrollbar thumb writes, rows restored and initialised).
- A menu that stops responding after a window switch is the game pausing the UI view while its
  window is not active, the view resumes on the next real input. Not a stall.
- A first round of the overhaul (rows of the controls page built ten per frame, the focus box
  and the scrollbar thumb moved with transforms, the visibility fixes) went into one build on
  the owner's word. The owner drove it. The lag was the same and the controls list came up
  empty, because the patched row build read the filter input before it existed and threw.
- The full record with every number and the engine's surface is `ui-lag-hunt-2026-09-06`.

## The deep dive, 2026-09-14

Reopened by the owner on 2026-09-13 ("We could not fix that at all before, but we can deep-dive on it?")
and picked as the one lane to work on 2026-09-14 (DEC-019). Five angles from the exe, the UI files and the
hunt's sessions, no new run. The full record is
[ui-lag-deepdive-2026-09-14](../docs/research/ui-lag-deepdive-2026-09-14.md).

The lag is five separate costs.

- **The controls page freeze** is the navigation library scanning the whole page once per new row per
  section, in script, while the rows are not yet in the document,
  [BUG-025](BUG-025-controls-page-scans-the-page-once-per-new-row.md).
- **Interaction** is one Cohtml style and layout task per UI update that grows with the page, about 50 to
  60 microseconds per element. What starts it and what it does inside Cohtml is still unknown.
- **The pit menu and its pages** update the UI one frame in three,
  [BUG-024](BUG-024-pit-menu-pages-update-the-ui-one-frame-in-three.md).
- **Document loads** rebuild every component, with the stylesheets parsed again each time,
  [BUG-027](BUG-027-ui-stylesheets-are-read-and-parsed-again-on-every-page-load.md), and vehicle setup
  built twice per open, [BUG-026](BUG-026-vehicle-setup-asks-for-the-setup-twice-per-open.md).
- **The HUD while driving** is small on the render thread, 5 to 9 ms a second.

Corrections to the evidence above. The "5,000 to 11,000 forced layout reads" force nothing, Gameface
returns the last solved layout. The synchronous list build is 17 to 52 ms and the 260 to 360 ms freeze is
the navigation scans three frames later. Hover focuses nothing, the handler that would is never
registered. "12 to 29 fps" on vehicle setup is the page's tick rate on a view advanced one frame in three,
the frames presented about three times faster. Every page switch is a document reload only when the target
is a different document. And the render thread waits for the whole UI job, not only its layout, which is
why moving layout to a mod thread changed nothing.

## Fix

Won't fix until 2026-09-14, the owner's call on 2026-09-06 after two rounds. The owner wrote "NOT ours to fix right now and
it appears that you cant fix right now either. Remove everything related to UI." The cost was read as
sitting in the game's UI pages and scripts, where no engine lever of the DLL reached, and every UI related
piece was removed from the mod (DEC-010).

Reopened on 2026-09-14 (DEC-019). Fixed on branch `fix/ui-lag` over seven probe laps
([responsive-ui-rounds-2026-09-15](../docs/research/responsive-ui-rounds-2026-09-15.md)), shipped as
`[engine] responsive_ui`, on by default ([responsive-ui](../docs/systems/responsive-ui.md), DEC-020).

- **Interaction** was a hover change restyling the whole page, 1,100 to 1,300 elements for 50 to 65 ms,
  because four generic selector parts (`div:hover`, `div:focus`, `.component-body:hover` and `:focus`)
  flagged every container as hover dependent and each flagged ancestor's subtree was restyled. Fixed by
  serving the stylesheet with those parts narrowed (`f74523e`) and skipping the sibling walk of state
  invalidations (`13f4308`).
- **The pit menu and its pages**, BUG-024, the menu refresh fix (`f2792ad`).
- **The controls page sliders**, a refresh storm of 24 to 34 full rebuilds a second, coalesced to one every
  100 ms (`f2792ad`).
- **The controls page freeze and vehicle setup**, BUG-025 and BUG-026, the page fixes (`5ef8d7d`, shipped in
  `6848b45`).
- **Page opens**, Cohtml matching 2,142 listed rules per element and copying custom element names per
  compare, and the frame thread parsing stylesheets, the style matching fix and the resource work move
  (`6848b45`). What they still cost is BUG-028, the stylesheet reparse BUG-027.

## Verification

Owner verified in game, lap by lap. After the stylesheet the owner wrote "holy shit that worked. we are not closing UI
this time", hover, fast scrolling, sliders and switching smooth. After the menu refresh fix and the slider
coalescing the owner wrote "holy moly it works!". After the style matching fix and the resource work move the owner wrote "works enough
i guess". Measured, a restyle went from 14.0 to 6.3 µs a node between the last two laps, and the settings
and controls open from 451 to 328 ms over budget.
