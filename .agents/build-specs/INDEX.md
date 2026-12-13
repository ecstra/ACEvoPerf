---
name: build-specs-index
kind: doc
description: index of the build specs, one per branch, open first
updated: 2026-12-13
links: [INDEX.md]
---

# Build Specs Index

One build spec per branch, what it builds and how it proves it, open first.
Built by the brain tool from the folder it lists.

## Acked

- [BUILD-004](BUILD-004-exception-diagnostics.md), a development build logs every exception in the game's process with its type, thread and throw site, to name what leaves the scheduler's lock taken

## Closed

- [BUILD-001](BUILD-001-foundation.md), Agent Setup as a project, the rules, slim docs and an empty Rust workspace with green gates
- [BUILD-002](BUILD-002-pass-through-proxy.md), the entry crate's dstorage.dll hands every DirectStorage call to the game's own runtime and logs what it found
- [BUILD-003](BUILD-003-memory-diagnostics.md), a development build samples the game's video memory and the process's memory four times a second, lined up with PresentMon
