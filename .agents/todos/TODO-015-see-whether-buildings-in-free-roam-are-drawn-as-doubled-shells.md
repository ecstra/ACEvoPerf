---
name: TODO-015-see-whether-buildings-in-free-roam-are-drawn-as-doubled-shells
kind: todo
description: the owner saw the shell of a building behind the building while it loaded, and a hidden second shell drawn every frame would be work saved for the stable 80 fps
updated: 2026-12-23
links: [plans/free-roam-at-80-fps.md]
author: ecstra
editor: ecstra
status: open
by: owner
area: render
born: 2026-12-23
---

## What

The owner's words of 2026-12-23, on a free roam replay that was still loading. "You can also see the shells of the building for some reason that is behind the building? how much duplicate objects do they even have?"

His screenshot shows a long white building with open window holes, through which more walls and the sky can be seen. It may be one building in several pieces, of which the windows had not come yet, or a second shell inside the first.

## Why

A shell that nobody can see once the building is whole still costs its triangles in every pass that draws it, unless the culling hides it.

## Done when

The objects of that building are listed from a captured frame or from the package, with what lies on top of what, and the time the hidden ones take in a frame is known. If it is worth it, it goes into the plan for a stable 80 fps.
