---
name: virtualprotect-works-on-whole-pages
kind: memory
description: changing protection on padding in a code page takes execute away from the code on that page
updated: 2026-12-13
links: []
author: ecstra
editor: ecstra
type: project
---

`VirtualProtect` changes the protection of every page the range touches, not only the bytes asked
for. Making padding inside a code section writable took execute permission away from the code sharing
that page, which was the code doing the write, and it faulted on its next instruction fetch.

Learned on 0.9.1 while adding exports to the running exe for the Agility SDK experiment. It was
caught on a throwaway test exe and would otherwise have been a startup crash on a player's machine.

Apply it to anything that writes into a mapped image. Never pick padding in an executable section,
prefer writable data, and put the old protection back after.

