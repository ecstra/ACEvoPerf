---
name: TODO-006-the-planted-bug-check-runs-several-bugs-at-once
kind: todo
description: cargo mutants runs several jobs at once on the 16 core reference machine, so a gate run takes minutes
updated: 2026-12-16
links: []
author: ecstra
editor: ecstra
status: done
by: owner
area: tooling
born: 2026-12-16
done: 2026-12-16
---

## What

The owner asked for it on 2026-12-16, in his words "yeah add the parallel setting on the next branch", then for it at once, "add paralllization as well so its faster now itself?"

The planted bug check in the gates runs one planted bug at a time, so the tools branch's 903 took about half an hour on a 16 thread machine. Cargo mutants can build and test several at once, each in its own copy of the tree.

## How

Cargo mutants 27.1 refuses a `jobs` key in `.cargo/mutants.toml`, and the gate's command is Agent Setup's Rust rule, which the project never edits. So the count comes from the `CARGO_MUTANTS_JOBS` environment variable, set for the user on each machine that runs the gates, at about half its threads where memory allows, since each job holds a build of its own.

## Done when

A gate run with `CARGO_MUTANTS_JOBS` set passes and reports its time.

Done on 2026-12-16. With it at 8, the tools branch's last gate run tested 876 planted bugs in 15 minutes, every one caught, against about half an hour at one at a time, and passed whole.
