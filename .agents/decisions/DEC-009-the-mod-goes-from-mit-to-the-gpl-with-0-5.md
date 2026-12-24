---
name: DEC-009-the-mod-goes-from-mit-to-the-gpl-with-0-5
kind: decision
description: 0.5 and later are under the GNU GPL version 3 alone, with a permission to run inside the closed game, so whoever shares a changed version shares its code too
updated: 2026-12-24
links: [decisions/DEC-005-findings-are-written-up-and-published-with-each-release.md]
author: ecstra
editor: ecstra
date: 2026-12-24
area: project
status: standing
---

## Decision

ACEvoPerf 0.5 and everything after it is under the GNU General Public License, version 3 and no other, held by Gautam S (ecstra). The readme adds one permission under the licence's section 7, that the mod may be combined with the game and with the runtime libraries of Microsoft, NVIDIA, AMD and Intel, whose code is closed. Versions up to 0.4 stay under MIT, which cannot be taken back.

The owner asked for it on 2026-12-24 at 17:34, "should we switch licences to GPL in 0.5?", and named the holder at 17:37, "both are me. Just name my real name (and username in bracket)". He reads the final text before the release.

## Alternatives

- MIT as before: anyone may put the code into a closed or paid mod and share nothing.
- The GPL without the added permission: whoever shares a changed version could be held to the game's own code as well, which nobody but Kunos can share.
- Version 3 or any later one: a later text would apply without the owner having read it.
- The GPL, version 3 alone, with the permission: chosen.

## Consequences

- 0.5 is new code with one author, so nobody else has to agree. From the first outside contribution on, another change of licence needs that person's word too.
- Kunos cannot copy the code into the game without asking the owner. The causes and fixes as ideas stay free to use, which is what the write-ups of DEC-005 are for.
- All eight outside crates in the lock file are offered under MIT or Apache 2.0, one with the Unicode licence beside it, and the GPL's version 3 allows all three. A new one is checked against it too.
