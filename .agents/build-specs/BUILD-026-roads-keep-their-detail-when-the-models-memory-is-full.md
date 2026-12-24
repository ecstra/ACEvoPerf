---
name: BUILD-026-roads-keep-their-detail-when-the-models-memory-is-full
kind: build-spec
description: road pieces always get the detail the view asks for, and every model placed on its own is measured from where it stands, so the ground no longer comes up through the road
updated: 2026-12-24
links: [bugs/BUG-004-the-terrain-shows-through-the-road-in-free-roam.md, docs/systems/directstorage-and-video-memory.md]
author: ecstra
editor: ecstra
status: draft
branch: fix/roads-keep-their-detail
born: 2026-12-24
---

## Goal

In free roam the ground comes up through the road, sometimes after some minutes in one place. The road piece under the car has then lost its detail, and its coarsest version lies below the ground. After this a road near the player always has the detail it should, however full the memory is.

## Behaviour

- The game's mesh streamer goes through the models the last frame drew on every fourth call, sorts them by distance and gives each the step of detail the view asks for, as long as its budget lasts. What no longer fits gets a coarser step. The mod changes two things in that and nothing else.
- **A road piece always gets the step the view asks for.** It enters the game's list with the mark the game has for models its budget does not hold back, which also sorts it first. The step stays the one the view asks for, so a road far away stays coarse.
- A road piece is a model of kind 6. All 2,710 placed road pieces with more than one step are of that kind, and none of the 4,378 other models read from the map's files is. The 291 placed pieces of another kind have a single step, which is always there.
- **A model placed on its own is measured from where it stands.** The game measures to the middle of the model as it lies in its file, before it is put in its place. The right box is handed to the same function, and the mod has the game read that one.
- One log line says the roads keep their detail, or why not. The summary at exit says how many road pieces the budget would have held back.

## Edge cases

- A budget with no room at all, as on a 6 GB card after a graphics change. The roads still get their steps, about 3 MB of data and 8 MB of memory for the 220 pieces of one view. Everything else is held back as before.
- A card with 8 to 24 GB, where every model fits. Nothing is held back, and nothing changes.
- A road out of view. It goes down to its coarsest after 2 s as before and comes back with the next load once it is seen.
- A model drawn many times at once, such as a tree. The game measures those to the nearest box already, and the mod leaves them alone.
- A model that stands at the origin of the map, with its place already in its file. Both boxes are the same then, and so is the distance.
- A race track. Its surface is no model of kind 6, so only the right distance applies.
- The game writes its own mark into the list, for the models it never holds back. It stays.
- NVIDIA, AMD and Intel, any resolution. The work is on the processor alone, inside the game's own list. The step the view asks for follows the resolution by itself.
- A game build whose places or bytes differ. Nothing is changed, with one line. Each of the two stands down on its own.
- Proton. No call into Windows is added.

## Out of scope

- The room itself. About 460 MB of the models' memory is lost to rounding, which the video memory work takes up.
- Things that pop up at the edges of a section, BUG-024, cars below the ground, BUG-018, and traffic that sinks or jumps, BUG-013. A road that went down may explain some of the last one, which the drive after this can show.

## Decisions

- **Is this the best method?** The cause was read from the exe and the game's own files, and it fits the owner's picture. His road piece at 2986, 5379 has steps of 330, 66 and 22 triangles. Put in its place over the ground's own heights, the first two lie 3 cm or more above the ground everywhere, and the last lies below it from the car to a straight line across the road, with a jagged edge behind, as in `ground-came-up.webp`. Of 161 road pieces around that village none has ground over it at the finest step, 2 at the middle one and 56 at the coarsest, up to 42 cm in the worst tenth.
- Roads come last because of the distance, 5.8 to 6.9 km for all 220 pieces in the snapshot of 2026-12-22, where the nearest was 20 m away and at its coarsest.
- The right distance alone was the first idea, one instruction of seven bytes. Played over that snapshot it changes nothing. The budget was past the nine tenths up to which the game loads anything finer, so all 213 models that wanted more went without, whatever their order. It is kept as the second part, since where there is some room it goes to what is near, people and roadside things among them.
- The game's own mark on the model was weighed. The game then loads the finest step at any distance, 28 MB of data and about 67 MB of memory for one view. The mark in the list alone costs a tenth of that.
- A distance of 0 for roads was weighed. It fails in the same full budget as the right one.
- A bigger budget was weighed. It hides the fault on this laptop and not on a smaller card, and takes the room from the textures.
- Lowering the ground under the roads was weighed. It would have to change the map's heights, and cars and grass stand on them.
- **The weakest point** is that the owner's picture and the road's step at that moment were not recorded together. In the launch with the recorder a road beside the car lacked detail for 5 s and never fell to its coarsest, and the ground did not come up, which fits and does not prove. So the proof below makes the memory full on purpose.

## Proof

- Tests of the stub that marks a road, that it keeps the game's own mark and leaves other kinds alone, and of the bytes that read the right box.
- `brain gates` green.
- A development build that holds the models' budget down to a number from a file, for this test alone. The same replay twice at 600 MB, first without this fix and then with it. Without it the ground comes up in the pictures, with it no road piece lacks detail in `acevo_roads.csv` and the ground stays down.
- A plain pass and a drive at the full budget, with the same frame rate as before and the roads' distances in `acevo_roads.csv` as they are.
- What only other machines can show is a real card with less memory, TODO-018.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | pending |
| 2 | The two places in the game, with their bytes, and the stub | | agent | pending |
| 3 | The feature's crate, its log line and its summary | | agent | pending |
| 4 | The budget held down for the test, in the development build | | agent | pending |
| 5 | The docs and BUG-004 | | agent | pending |
| 6 | The gates green | | agent | pending |
| 7 | The owner's two replays and a drive | | agent | pending |

