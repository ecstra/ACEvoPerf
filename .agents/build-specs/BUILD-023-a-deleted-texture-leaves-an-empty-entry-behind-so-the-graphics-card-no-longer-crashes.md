---
name: BUILD-023-a-deleted-texture-leaves-an-empty-entry-behind-so-the-graphics-card-no-longer-crashes
kind: build-spec
description: the mod empties a texture's entry in the card's list as the game takes its number back, so a stale number reads black in place of a crash, and a development build finds who holds the stale number
updated: 2026-12-24
links: [bugs/BUG-015-the-graphics-card-faults-while-the-game-drops-a-lot-at-once-and-the-game-ends.md, bugs/BUG-017-things-show-in-the-wrong-place-and-shape-after-a-jump-then-pop-right.md, docs/ops/measuring.md]
author: ecstra
editor: ecstra
status: closed
branch: fix/empty-the-entry-of-a-deleted-texture
born: 2026-12-23
done: 2026-12-24
---

## Goal

The graphics card crashes, and at times takes the whole laptop with it, when the game draws with a texture it has already deleted. After this such a mistake shows as a black patch at worst, and the game goes on. A development build also names who made the mistake, so that it can be put right at its root.

## Behaviour

- Shaders find a texture by its number in one long list on the card. As the renderer starts, the game fills every place of that list with an empty entry. When it deletes a texture it gives the number back and leaves the old entry standing.
- With this, the mod writes an empty entry into the place before the number is given back, the same one the game writes at its start and through the game's own two functions.
- That happens where the game gives numbers back already, two frames after the texture was let go of, when the card is done with the frame that let go of it.
- A shader that still holds the number reads zeros, which is black, or fully smooth for a roughness texture. No memory is read, so the card does not fault.
- A number that is given out again gets its new entry from the game as it does today.
- One log line says the entries are emptied, or why not. The summary at exit says how many were, the most in one frame and the longest one frame took over it.
- `texture-entries` in `acevo_leave_out.txt` leaves it out of a development build, as with the other fixes.

A development build also carries a probe that looks for the real mistake.

- It keeps a copy of what the game writes into the memory of the ground's own materials, 35 of them on the Eifel map, and reads each material's texture numbers from it.
- Once a frame it holds them against the numbers that were given back. The first time a material names one, a log line has the material, which texture it is, the number and how long ago it was given back.
- When a write changes one of those numbers, a log line has the old number, the new one and the place in the game's code the write came from.
- The summary at exit says how often each happened. Where neither did and the ground still showed black, the numbers were right on the game's side and went wrong on their way to the card.

## Edge cases

- Thousands of numbers in one frame, after a jump. Each is emptied, and the log's longest time says what it cost.
- A number outside the list's range, or -1. It is passed on to the game untouched and nothing is written.
- The same number given back twice. It is emptied twice, which does no harm, and the probe logs it.
- Two textures that share one number through a mistake of the game's. Deleting one blanks the other for good, where today it would show a wrong texture or crash. The probe logs a number given back while a ground material still names it.
- A number for a buffer in place of a texture, since both live in the list. The empty entry is the one the game itself puts there at its start.
- The card still draws the last frame while an entry is emptied. The game rewrites entries in the same moment whenever a texture changes its detail, so this adds no new kind of risk.
- A loading thread asks for a number at that moment. It cannot get this one, since the number is given back only after its entry is empty.
- The renderer is made anew, or the game quits. The game empties its lists through the same place, and the mod does its part there as well.
- The mod's own code fails. The number is given back as today.
- A game build whose places or bytes differ. Nothing is changed, with one line.
- Proton and AMD cards. The same game functions run there, and no call into Windows is added.

## Out of scope

- Putting the wrong number right. That gets a plan of its own once the probe has named it.
- The two lists for memory shaders write to and for render targets. No fault pointed there.
- The wrong shapes and places after a jump, BUG-017, though the probe may explain them.

## Decisions

- **Is this the best method?** For the crash, yes. The cause as measured is one entry that led to memory gone for 1.2 s, read by the ground's shader, session `jump-3-crash-dump-20261223`. The game's code gives the number back at `0x1EA3C9A` and writes nothing. It holds an empty entry to be the safe state itself, since it fills the whole list with them at `0x1E90AAA` as it starts, and never does so again. So this puts back what the game relies on, for every shader and every object at once.
- It does not say why the ground had a wrong number, so alone it would be a patch over a symptom. That is why the probe is part of the same plan and not a later wish.
- **Holding deleted textures longer** was weighed. The one in the dump was gone for about 70 frames, so no wait that a 6 GB card can afford would have covered it.
- **Checking numbers in the shaders** was weighed. It would need every material shader replaced, and a shader cannot tell a live entry from a dead one.
- **Finding the wrong number first** was weighed. Without the first part each try ends in a crash that can take the laptop down, and with it the game runs on and the log fills.
- **Emptying through the mod's own calls to the card's driver** was weighed. The game keeps two copies of the list and its own functions write both, so calling those leaves nothing to get wrong.
- It is a feature of its own, the crate `acevo-texture-entries`, with its place in the game in `acevo-hook`. The probe lives in `acevo-diag`.
- The branch is cut from 0.5 after the testbench branch is merged, since the jump test that proves it lives there.
- **The weakest point:** a stale number that did no harm so far, because other memory still lay at the old address, now shows black for as long as it is used. Someone may see a short black patch where there was a wrong texture before. The owner's eye and the count in the log decide whether that matters. The cost of a frame with thousands of deletions is the other one, and the log measures it.

## Proof

- Tests that an entry is emptied before its number is given back, that a number outside the range is left alone, that a failure still gives the number back, and of the counts in the summary.
- Tests of the probe's rule, for a number given back, one given out again, a changed number and a number given back twice.
- `brain gates` green.
- The jump test with all other fixes left out, 300 jumps in ten rounds, and no fault. At the rate so far, one in 57, that comes about by luck less than once in 100.
- The same with every fix on.
- NVIDIA's crash monitor runs beside both, so that a fault of another kind leaves a dump.
- A normal free roam drive of the owner's, with no black patches he did not see before, and the longest frame's cost in the log under a tenth of a millisecond while driving.

## Changes

- 2026-12-23, while building. The game keeps its own copy of each material's values in normal memory, so the probe reads the texture numbers there and needs no copy of its own. It did so on one frame in eight at first, since the read takes some 50 microseconds.
- 2026-12-23, while building. A changed number is logged with the old and the new one and how long ago the new one was given back, and no longer with the place in the game's code, which a read of the values cannot tell.
- 2026-12-23, while building. The probe also looks at every write to the memory on the card that all materials share, and logs one that lies over a ground material's values and comes from another. That is the way the ground could follow another object's numbers while its own are right.
- The log also has a line for the first entry emptied, so a launch that ends in a crash shows that the fix was at work.
- `docs/systems/texture-numbers.md` is new and holds what was read of the game for this.
- **2026-12-24, the first launch, a development build of 3187929 with the five other fixes left out, session `entries-1-alone-20261224`. No fault in 291 jumps**, nine rounds of 30 and one stopped after 21. At one in 57 that comes about by luck less than once in 100. The monitor wrote no dump and Windows logged no fault.
- It emptied 844,755 entries, 3,274 at most in one frame, and 1.33 ms at most went into it in one frame. That was a jump. What it costs while driving waits for the drive.
- The probe found nothing while the replay ran. No number of the ground's materials changed, and nothing was written over their values. The 74 it logged came as the owner left the replay, when the ground goes with its textures. So the wrong number either came and went between two looks, eight frames apart, or it came about on its way to the card. The probe now looks on every frame, counts a deleted texture only where the ground's next frame is still drawn with it, and watches the ground's own values too, which hold the table that leads to the materials.
- The owner saw holes in the ground, some of which stayed. They are sky and no black texture, and the reason is the full texture pool. The game kept its pool at 1,024 MB in this launch, where it had 1,158 in the ones before, since it found 99 MB less room at its start. From the second round on the pool was full 28 to 50 percent of the time and 5,251 first loads gave up. The ground held as much of it as in the launches before the fix, 6,700 to 7,100 tiles on average against 6,600, so the fix did not bring that on. The second launch, with every fix on, shows whether holes stay when the pool has room.
- **2026-12-24, the second launch, a development build of 5e2c21c with every fix on, session `entries-2-all-20261224`. No fault in 270 jumps**, nine rounds. Both launches make 561 jumps, which come through by luck at one in 57 less than once in 10,000. The pool had 1,222 MB, was never full, and no load gave up. The ground waited for room 136 times, 2.7 s at the longest. No hole in the ground stayed, as the owner confirmed, so the ones of the first launch came with the full pool.
- 804,077 entries were emptied, 5,967 at most in one frame and 1.01 ms at most in one frame.
- The probe looked at 71,629 frames, each one, and again found nothing while the ground was drawn. So the ground's numbers are right in the game's own memory and nothing else is written over them on the way through the game's own call. At the old rate some five of the wrong reads should have come up in those jumps, so the wrong number most likely comes about on the card's side, which the probe cannot see. That part of BUG-015 stays open.
- A development build now logs the emptying's cost every 10 s, so the drive's cost stands apart from the loading screen's.
- **2026-12-24, the owner's drive, a development build of bbb63a9 with every fix on, session `entries-3-drive-20261224`.** Five minutes of free roam, the way out and a second visit, with no fault. While driving, the costliest frame of each 10 s spent 17 to 63 microseconds on it, with peaks of 96, 98 and 150. So the tenth of a millisecond the plan asked for was passed once, by half. Leaving free roam cost 1.02 ms in one frame, on a loading screen.
- The game gave back some 22,000 numbers every 10 s while driving, about 30 a frame, which TODO-017 follows up.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The testbench branch merged into 0.5 as it stands, on the owner's word | BUILD-022 | agent | done |
| 2 | The tests of the rule and of the probe | | agent | done |
| 3 | The places in the game for 0.10.2 and the hook | | agent | done |
| 4 | The feature, its log lines and its name in the leave-out file | | agent | done |
| 5 | The probe for the ground's materials | | agent | done |
| 6 | The docs, BUG-015 and measuring | | agent | done |
| 7 | The gates green | | agent | done |
| 8 | The jump test, 300 jumps without the other fixes and 300 with them | | owner | done |
| 9 | The owner's drive | | owner | done |
| 10 | What the probe found, and a plan or a bug for it | BUG-015 | agent | done |
