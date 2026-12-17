---
name: TODO-005-keep-the-mod-working-through-game-updates-such-as-0-10-2
kind: todo
description: how the mod stays a permanent mod when Kunos ships 0.10.2 and later updates, to be discussed with the owner
updated: 2026-12-17
links: []
author: ecstra
editor: ecstra
status: done
by: owner
area: stability
born: 2026-12-16
done: 2026-12-17
---

## What

The owner's words on 2026-12-16.

"Kunos said 0.10.2 will come as a hotfix addressing the critical bugs. We don't know yet what it will do. So, for this to stay as a permanent mod, we have to do something about it. We shall discuss this later."

## Why

Every patch, hook and offset names the game build it was read from and stands down on any other build, so each game update turns the mod's fixes off until they are read again from the new exe.

## Done when

The owner and the agent have agreed how the mod keeps working across game updates such as 0.10.2, and the agreed way is filed as a plan step or a build spec.

## Progress

On 2026-12-16 the owner set the direction in DEC-007, a mod that replaces the game's slow parts with its own and stands down clearly on an unknown build. The mechanism for that is recommended in `docs/research/staying-working-across-game-updates.md`. The plan step waits for the owner to say the build continues.

0.10.2+release.122 came out on 2026-12-17. Every patch stood down on it as built, and BUILD-011 now tells the player once per unknown version, proven by the owner's launches that day, the box shown on the first and not on the second. Left is bringing the patches over to a new build, the port command the research recommends, which 0.10.2 is the first case for.

Done the same evening. BUILD-013 gives each game build its own table of patch spots, and 0.10.2's, found by hand, brought the hang guard, the pool capture and the exit summary back, proven by the owner's launch at 21:59 with no box and no hang. The port command that finds a new build's spots by itself is TODO-009.
