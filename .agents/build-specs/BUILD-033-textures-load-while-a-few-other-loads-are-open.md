---
name: BUILD-033-textures-load-while-a-few-other-loads-are-open
kind: build-spec
description: the game loads no texture for a whole second where any other loading job is open, which holds up more than half of the blurry pixels that have their room, and a few open jobs no longer do that
updated: 2026-12-25
links: [bugs/BUG-023-signs-and-posters-get-sharp-one-to-two-seconds-late-at-speed.md, docs/systems/texture-streamer.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/textures-wait-for-their-load
born: 2026-12-25
done: 2026-12-25
---

## Goal

Textures the game has already given room to wait for seconds, since one open loading job of any kind stops all texture loads until the next look a second later. After this a few open jobs no longer stop them, so what comes into view gets sharp up to a second sooner.

## Behaviour

- As the game asks how many loading jobs are open before a pass of its texture streamer, the mod answers none where there are 64 or fewer. The pass then loads as it does with none open, up to its 128 textures.
- With more than 64 open the game gets the true number and only drops textures, as today.
- What is loaded, in which order and into how much room stays with the game and with the rule for what is on the screen.
- One log line at the start says the rule is in. The summary says how many passes came due, how many found jobs open, and how many of those were let through.

## Edge cases

- A loading screen and a jump in a replay, with thousands of jobs open. The rule does not apply, so nothing is added to a full list, BUG-016.
- A pass whose own 128 loads are still under way a second later. Up to 64 left the next one may load, with more it waits. So a slow disk is not handed more than it can do.
- A texture whose load is under way as the next pass comes. The game checks for that itself and starts no second one, `0x217C2D0`.
- A full pool. The game still holds each load against the room, and a load that waits for tiles is cancelled as before. Loads still under way count as used, since a load notes its tiles as waited for when it is asked for, `0x1EA7630`, before its job is made, and a pass adds those to what the textures hold, `0x2189865` and `0x2189CE2`.
- NVIDIA, AMD and Intel, 6 to 24 GB, any resolution and Proton. The rule is a number of jobs and touches no graphics call. A larger pool has fewer loads and gains less.
- A game build whose bytes differ. The game's own rule stays, with one line.

## Out of scope

- Looking more often than once a second. It would help signs at speed most, and what a pass costs the game's own thread has to be measured first. It stays with BUG-023.
- The size of the pool, set aside with BUILD-032.

## Decisions

- **Is this the best method?** The cause is one question in the game's code, asked in one place, so it is answered there. The other ways were played on paper with the recorded grants, `logs/tools/late_play.py`. The paper gives more blur than was measured, 2.6 to 3.0 for 1.7 to 2.4 of 100, so it shows the direction and not the size.

| Pixels short on paper, of 100 | Replay, `people-1` | Drive, `people-1` | Replay, `car-1` |
|---|---|---|---|
| As the game does it | 2.57 | 2.86 | 3.00 |
| Up to 5 jobs open | 1.72 | 2.29 | 2.63 |
| Up to 16, and up to 64 | 1.68 | 2.29 | 2.37 |
| No such rule and 256 loads a pass | 1.80 | 2.25 | 2.09 |

- More loads a pass was weighed. It helps one recording and harms another, and it hands a slow disk more at once.
- Taking the rule out whole was weighed. It gives no more than 64 does, and then a loading screen would get texture loads on top of its thousands.
- A larger pool was weighed. It took the replay from 2.6 to 1.0 of 100 on 2026-12-24 and brings the risk BUILD-032 names. Of the pixels that wait here only 1 to 7 of 100 wait for room.
- **The weakest point** is that the game's makers may have put the rule in for a reason that is not known. The likely one is loading screens, which keep it. More loads at once could cost frames, so the launch compares the slowest frames. In three passes the seconds with the most loads had no slower frames than those with none.

## Proof

- Tests of the rule at no job, 1, 64, 65 and thousands, and of the answer handed to the game.
- `brain gates` green.
- **One launch**, a pass of the usual replay and some minutes of free roam. Pixels short of their detail fall below the 1.7 of 100 of `people-1-20261224`, fewer textures wait over 3 s, and the frame rate and the slowest of 100 stay as they were.
- By eye, signs and buildings that come into view at speed.
- What only other machines can show is a slow disk, TODO-018.

## Changes

- 2026-12-25, 09:05 to 09:22, the launch, `logs/loads-1-20261225/`, a whole pass of the usual replay and 3.5 minutes of free roam. 397 of 1,003 passes came with other loads open and 312 of those loaded their textures.

| The same replay | `car-1` | `people-1` | Now |
|---|---|---|---|
| Pixels short of their detail | 2.4 of 100 | 1.7 of 100 | 0.5 of 100 |
| The same of signs alone | 9.6 | 11.6 | 6.9 |
| Textures that left the view before they were sharp, a minute | 27 | 33 | 12 |
| Textures that waited over 3 s, over 10 s | 2,217 and 425 | 2,325 and 685 | 1,200 and 56 |
| Frame rate, slowest of 100 | 71.9 and 47.3 | 71.8 and 47.9 | 72.3 and 47.7 |
| Clock of the card | 1,687 MHz | 1,687 MHz | 1,717 MHz |
| Pool | 1,264 MB | 1,224 MB | 1,247 MB |

- The gain is larger than on paper. The larger pool of 1,699 MB had 1.0 of 100 on 2026-12-24. The pool is not behind it, since `car-1` had the most room and the most blur.
- The frame rate is the same, the small rise goes with the clock. No place of the replay got slower. Three pictures of 153 changed, by leaves and people that move.
- Free roam had 0.8 of 100 pixels short where `people-1` had 1.8, 63.0 fps for 64.2, and 7 frames over 40 ms for 13, on other roads. The owner reported nothing odd.
- **Signs at speed are not cured.** On the highway 16.8 of 100 of their pixels were short, 9.1 in the drive before, which was another road at another speed. 8 a minute left the view before they were sharp. That is the second between two passes and stays with BUG-023.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The rule and the place in the game with its bytes, tests first | | agent | done |
| 3 | The docs and the gates green | | agent | done |
| 4 | The owner's launch | | agent | done |

