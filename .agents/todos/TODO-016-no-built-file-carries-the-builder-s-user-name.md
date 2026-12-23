---
name: TODO-016-no-built-file-carries-the-builder-s-user-name
kind: todo
description: the DLL holds paths of the Rust toolchain in the builder's own folder, 31 times in the player build of 8d3f333, and a release must carry none
updated: 2026-12-23
links: []
author: ecstra
editor: ecstra
status: open
by: agent
area: release
born: 2026-12-23
---

## What

A build on the reference machine writes the path of the Rust toolchain into the DLL for its panic messages, `C:\Users\<name>\.rustup\...`, and with it the builder's Windows user name. The player builds of 50def09 and 8d3f333 hold it 15 and 31 times. The project's rules let no path or log line the mod writes carry a user name, and a file players download is worse. Nothing with it was released.

Cargo's `trim-paths` and rustc's `--remap-path-prefix` are the two ways to look at first.

## Done when

- A build made the way a release is made holds no user name, checked by a search over the zip's files.
- That check is part of the release, so it cannot come back unseen.
