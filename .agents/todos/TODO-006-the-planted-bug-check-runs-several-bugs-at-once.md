---
name: TODO-006-the-planted-bug-check-runs-several-bugs-at-once
kind: todo
description: cargo mutants runs several jobs at once on the 16 core reference machine, so a gate run takes minutes
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
status: open
by: owner
area: tooling
born: 2026-12-16
---

## What

The owner asked for it on 2026-12-16, in his words "yeah add the parallel setting on the next branch."

The planted bug check in the gates runs one planted bug at a time, so the tools branch's 903 took about half an hour on a 16 core machine. A `jobs` setting in `.cargo/mutants.toml` lets cargo mutants build and test several at once, each in its own copy of the tree.

## Done when

`.cargo/mutants.toml` sets the jobs, the gates still pass, and a gate run on the next branch reports its time.
