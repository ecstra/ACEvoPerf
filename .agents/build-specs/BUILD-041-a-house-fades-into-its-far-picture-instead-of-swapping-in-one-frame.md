---
name: BUILD-041-a-house-fades-into-its-far-picture-instead-of-swapping-in-one-frame
kind: build-spec
description: everything solid that stands around a track fades between the steps of its detail and where it appears, as trees do, so nothing of it changes in one frame
updated: 2026-12-25
links: [bugs/BUG-031-houses-jump-to-a-finer-detail-with-no-blending-as-one-comes-closer.md]
author: ecstra
editor: ecstra
status: dropped
branch: fix/houses-that-swap-to-a-flat-picture
born: 2026-12-25
done: 2026-12-25
---

## Goal

As one drives along, lamps, parked cars, signs, walls and the parts of houses swap to a finer step in one frame, whole houses appear in one far away, and 23 houses turn from a painted picture into the real thing 36 to 64 m ahead. After this each of them fades over about a second at 100 km/h, so nothing solid jumps.

## Behaviour

- A solid model the mod picks fades between two steps of its detail over the width of the coarser one, as the game already does for plants. Today the game takes such a width, draws both steps, and fades neither.
- Everything that stands around a track gets such a width from the mod, at each swap of its detail and at its end, where it appears or goes. In the game's files that is 2,161 models.
- The 23 houses, whose next step is mostly made of a material no finer step has, swap twice as far away too, if step 5 finds it cheap enough.
- The width is 12 m to each side of a swap, half its distance at the most, and 24 m past an end. The whole fade takes 0.9 seconds at 100 km/h and twice that at 50.
- The far picture fades in over the solid house first, and only once it is whole does the house fade out. That is the game's own order, and the one the literature asks for.
- Both steps are drawn in that stretch alone.
- What a model asks to have loaded follows from the steps it is drawn with, `0x2139020`, so the finer step is asked for at the new distance too.
- The summary says how many models got a width and how many of their materials fade.

## Edge cases

- A step or an end that has a width of its own keeps it. Trees, plants, people, cars and pieces of road are left alone, and so is what is made of glass or paint alone.
- Two fades of a small thing overlap. One step is whole at any place, so there is never a hole.
- A step that starts in front of the one before it stays as it is.
- A model smaller than 4 m fades where its file says and never goes farther.
- A solid material's file gives its opacity as 0, since nothing reads it. With the fade on, the wall would vanish. So the mod has such a material count as wholly opaque in the same step, and where it cannot, the material does not fade.
- The finer step is not loaded yet as the fade starts. The game draws the step it has, as today.
- The first time a wall fades the game has to build a pipeline for it, 27 to 53 ms on one of its own threads. What it draws until then is not known yet and is looked at first, step 2.
- The sun's shadow. The game gives its shadow passes no width, so the shadow swaps at once as today, only farther away.
- **NVIDIA, AMD and Intel.** The fade is the game's own program, which every card runs for bicycles' chains and plants today.
- **6 to 24 GB.** The finer steps of the houses are loaded from twice as far. How much that is gets measured in step 5, and the game's own budget for models still holds.
- **Any resolution.** At 4K a house covers four times the pixels it does at 1080 lines, so the swap alone would show more. The fade does not depend on it.
- A game build whose bytes differ. It stands down with one line.

## Out of scope

- Trees and shadows that pop in, BUG-032.
- Things that are loaded late, and things that move, both under Changes.

## Decisions

- **Is this the best method?** The cause is read from the game's code. A model's distances and widths go from its file to the card in one function, `0x212A650`, at `+0x64` and `+0x68` of a step. The depth pass picks its program in `0x213B200`. For a solid material it takes none that could drop a pixel, unless the material's own switch `dithering` is on, field 25 of its file and `+0x94` in memory. None of the 2,164 track materials read has it on. So the game can do this and its data never asks for it. The fix asks for it.
- **What papers and other games do** was read on 2026-12-25 on the owner's word, `docs/research/how-games-hide-a-model-that-changes-its-detail.md`. A fade in this order is what TU Wien's paper on the question recommends, and under a second is enough. Nanite needs no fade, and needs its own model format and rasteriser for that. Forza Horizon 6 makes painted far houses too, and better impostors would have to be baked out of the game's content, which never ships. So nothing better was found that a mod can do.
- **The pattern of the dropped pixels** moves each frame, `ditherTemporalOffset`, and the sources do not agree on whether it should. Step 5 looks for it in the pictures. Should it show, NVIDIA's blue noise masks are the way out, at the price of a depth program of our own.
- **A fade by time instead of distance** was weighed. It would end by itself where the player stops in the middle of it. The game's culling keeps nothing from frame to frame, so it would need a store of its own on the card. Both steps are solid or nearly so in the middle, so standing still there shows a mix and no hole.
- **Setting that switch on the materials** was weighed. The houses share their walls, `stucco_white` and others, with whole towns, and all of those would lose the quick depth pass. So the mod answers for the switch model by model, where the draw is made.
- **Moving the swap farther out alone** was weighed. At three times the distance the jump is a ninth as large and still a jump. The old mod moved all distances out and pop in stayed.
- **The fade alone, at today's distance,** hides the jump, and the flat picture still stands 36 m from the car. The paper warns that a later swap costs by the square of its distance. So the distance is a choice of its own, made by the replays' numbers and pictures in step 5.
- **Twice and not three times.** Three times adds 50,000 triangles beside a house in the middle and 191,000 at worst, as measured for BUG-031. Twice is reckoned at three eighths of that, by the ground covered, some 19,000 and 72,000. It was not measured.
- **A list of the 23 houses by name** was weighed. The rule finds exactly those 23 among all houses, and it goes on working when the game adds a map.
- **The weakest point** is the opacity of 0. A mistake there makes a wall vanish instead of fade. So step 2 checks it before anything is built on it, and the mod stands down for a material it cannot read back as opaque.

## Proof

- Tests first. The rule over made up models, the 23 houses' shape among them, one with a width of its own, a tree and a small one. The width and the distance over made up steps. The choice of the depth program over made up materials, solid, see through and already fading.
- The game's own depth program run outside of the game on the owner's card, over a wall whose opacity is 0, before and after the mod's values. The wall is whole at both ends of the fade and never has a hole with both steps drawn.
- `brain gates` green.
- The short replay `logs/replays/ringwerk-there-and-back.rpy` and the usual one with houses in view, each without the fix, with the fade alone and with the fade at twice the distance, for the card's cost and the pictures around a swap.
- One launch by the owner, driving through a town of the Eifel.

## Changes

- 2026-12-25, 17:25, the owner's ack, "Build it".
- **The material's own switch is no way in.** Read further for step 2. `dithering` also turns on the effect of a ghost car, whose share a house's material does not have, so it counts as 0 and the whole wall is dropped, `0x1FEF844` to `0x1FEF9FB`. So the mod leaves the switch alone. It tells the picking at `0x213B200` that the material drops pixels, for the one draw. The picking has two callers, `0x2131289` and `0x21329E5`.
- **The opacity.** `0x1FEEB00` records the draws of a pass and fills in a material's values for a draw that drops pixels. For a material with 0 and 0 it takes a scale of 1 and a cutoff of 0.05, so the wall would hang on the fourth channel of its texture. Both come from the material in memory, `+0xC8` and `+0xCC`. The mod writes 2 and -1 there for a solid material that fades, with which the channel has no say.
- **A missing pipeline is a missing wall.** `0x1FC9280` finds the pipeline of a draw, asks for one that is not there and gives nothing back, and the recorder then leaves the draw out, `0x1FEF381`. So the mod asks a second time there, for the solid one, until the fading one is built.
- **Where a model comes from its file.** `0x20C8040` makes it, `0x20CAA00` each step, with the distance from `+0x17C` and the width from `+0x188` of the file's own form. The mod steps in at `0x20C896B`, once the model has all its steps and before anything else knows it.
- **Only models the mod picks fade.** The first draft had every solid model with a width in its file fade, the pot of a plant among them. That would take in the trunks of trees, which have widths of up to 30 m, and give each the slower depth program in the forests, where the card has the least to spare. So the rule's own models fade and no others.
- **What counts as one of a track** is a path with a folder `tracks`, so no car's shell is taken in.
- **The two parts can be left out** in a development build, `model-fades` for all of it and `farther-houses` for the distance alone, for step 5. `acevo_fades.csv` has a row for each model that fades.
- **Tried outside of the game,** `logs/tools/fade.cpp`, the game's own depth program over a wall in two versions, in 9 steps of the fade, 16 places of the pattern and either version in front, on the owner's card and on Windows' software one. With 0 and 0 all of the wall is gone. With 1 and 0.05 it is whole only where the texture's fourth channel is 1. With 2 and -1 there is no hole in any of them, and the far picture's share goes 0, 25, 50, 75 and 100 of 100.
- **The first launch, 18:17 to 18:25**, `logs/houses-1-20261225`, development build 74aa937, one pass of the short replay without traffic. No house faded. `acevo_fades.csv` had 12 rows, three flagpoles loaded four times. The mod had left every material made of layers alone, and the game counts `UberMaterial` and `UberBiplanarMaterial` as such, which all houses and barriers have. So the launch serves as the one without the fix.
- **Walls of layers fade as well.** They take the cutoff from `+0xB0`, which the mod sets too. The owner gave his word at 18:35 to correct the test that said otherwise, "Yes, correct it (Recommended)".
- **Seven programs, each tried.** `0x1FAD021` says which program each number of a key stands for, `logs/tools/exe_techs.py`. A solid model that fades can get 2, 9 and 10 where it stands still and 1, 7 and 8 where it moves, 2 in two forms. The trial now gives each the layout and the values the game fills in for a solid wall. With 2 and -1 none has a hole. With the game's own 1 and 0.05 four of the seven can, by what the texture holds.
- **The game means solid walls to fade.** Three of the seven read a value `isOpaque`, which the game sets for every solid material, and leave the texture out where it is set.
- **The rule over the game's own files**, 404 models, the 23 houses, 375 barriers, 3 flagpoles, 2 trees kept as objects and a refueller. The houses, six barriers and the refueller go twice as far.
- **A halt of 1.5 s in that launch was not the fade,** BUG-035.
- **The second launch, 18:42 to 18:49**, `logs/houses-2-20261225`, development build ecc2e42, the same pass. 276 models got a width, 63 of them houses, and one pipeline was missing for one frame. No wall vanished in the pictures. It cost nothing that shows, 78.8 frames a second against 78.4, and the draws took 6.31 ms against 6.28.
- **It cured none of the owner's popping.** At 18:49 he wrote "I could still see details on houses popin and entire distant houses popin. none of the popin was solved unfortunately." The pictures of the two runs look the same.
- **Why, first.** None of the 23 houses makes its close swap in view in that replay. `swaps.py` counted swaps by distance alone and not by where the camera looked. So the replay could not have shown this fix.
- **Why, second.** The 23 are a small part. `logs/tools/events.py` goes over every model that stands around, by its place in the scenes and its distances in the files. In the 165 s about 1,750 swaps in view have a box of over 2,000 pixels, ten a second and 96 in the worst one, at 2:01. Lamps, parked cars, signs, fences, walls and the parts of houses make up most. It takes nothing off for what is hidden, and some 7,000 fences and rails are not in it.
- **Whole houses that appear.** 439 of the 840 building models have an end, `lodOut`, at 50 to 800 m in their file, 1.82 times that in the picture. Beyond it they are not drawn at all, and none fades there. 386 times in the 165 s one or a part of one does so in view.
- **All that is solid fades, on the owner's word of 18:52, "Yes, extend it".** At 18:54 he added "If that doesnt work, we can go back to the version before we started fade and pick something else." That version is `0.5`. He also gave his word that the fade's own tests may say so, "Yes, update them (Recommended)".
- **What the rule takes now.** Every thing that stands around a track, of any size, at each swap of its detail and at its end. Left out are pieces of road, `roadmeshes`, which lie on each other in layers and of which none pops in view in the short replay, and what is made of glass or paint alone, which no program of the depth pass draws. Over the game's files that is 2,161 of 3,975 models, 4,086 swaps and 2,014 ends. Of the 1,754 swaps in view with a box of over 2,000 pixels it takes 1,743, and of the 7,755 things that appear 7,094.
- **The end.** A model has a width for it too, `ditheredLodOut`, at `+0x40`. `0x212A9F2` hands it to the card, and the game's own culling lets the model stand that much longer, `0x212A82D`. None of the files sets it. The mod sets 24 m, half the end's distance at the most, which takes as long as a swap does.
- **Two fades that overlap leave no hole.** Small things swap at 5 and again at 10 m. Read in the culling shader, a step is whole from its own distance to the next one's, whatever the widths are, so one is whole at any place. All that an overlap costs is a third step drawn.
- **A step that starts in front of the one before it,** 17 in the files, stays as it is.
- **Only houses go farther.** Twice the distance stays with a close swap to another look on a model of 4 m or more.
- **What is not cured by this.** Glass has no program that fades, so both steps' windows are drawn over each other for that second. A thing that moves is drawn by `0x2131DA0`, whose step is picked at `0x213B4E0` by distance alone, so it still swaps in one frame. And a thing that is loaded late still appears at once. The game has a fade for that too, `appearedAt` and `appearsOver` in an object's record, not looked into yet.
- **The weakest point now is the cost.** A solid thing that fades gets the slower depth program at any distance and not in its stretch alone, since one draw holds all places of a step. With 23 houses that did not show. With 2,161 models it is not known, and the next pass measures it against the two there are.
- **The pass keeps ten pictures a second** over the first 4 s of every 20, from 0:20 on. At 0:40 and 2:00, the worst places of the short replay, they show each swap and how it goes. The pictures every two seconds stay as they were.
- **Two launches with development build 96296e3**, the first with the fade, 19:11, `logs/solid-1-20261225`, the second with `model-fades` left out, 19:22, `logs/solid-2-without-20261225`, each one pass of the short replay with 386 pictures. With the fade 2,899 models and 2,889 materials, 244 stand ins while the world loaded and no wall missing in the pictures looked at.
- **The cost does not show.** The draws took 6.47 ms with the fade and 6.50 without. 77.7 frames a second against 75.8, and the runs before had 78.4 and 78.9, so that is the spread from launch to launch.
- **That it cures what is seen is not shown.** `logs/tools/pops.py` follows each thing's box through the pictures and found 15 jumps of 522 with the fade and 16 without. The ones looked at were things hidden behind others. So the counts of swaps in view above are far too high, since most of those things cannot be seen, and neither count says anything of the fade.
- **The owner on the launch without it,** which he was told was without it. "shadows are still popping in, same with lighting. but this is way way less than normal." and "Some items are still popping in tho (some grass and stuff, perhaps apply the same fade to EVERYTHING?)". Why he saw less there than usual is not known.
- **One swap he named is found,** the roof that turns from dark to lit, BUG-036. It is a swap at 218 m that this fade covers. Its pictures stand on both sides of it and none within, so how the fade looks there is not seen yet.
- **Plants are next.** They are kinds 1, 2 and 8, which the rule leaves out, and their own fades are short or missing, BUG-032.
- **Plants fade too, on the owner's word of 19:43, "Yes, add them".** The rule takes kinds 1, 2, 3, 7, 8 and 9 beside 0 now, trees, low plants, cars far away, signs, shrubs and what floats. People, kind 4, cars, 5, and the ground, 6, stay out. A width the file has stays where it is the longer one.
- **A plant's swap fades over 12 m to each side, a quarter of its distance at the most,** so grass that swaps at 18 m in the picture fades from 16 to 21. Its end fades over 24 m, half its distance at the most, as for a thing.
- **Why a quarter.** The bench played three captured frames with our culling and longer widths for all things and plants, `culling.hlsl` changed in a copy. Half the distance costs 0.4 to 0.7 ms a frame and a quarter 0.1 to 0.4, village, cockpit at speed and rain. The two frames of the forest play with holes in the ground, so they say nothing, and the forest is measured in the next pass.
- **What the bench does not hold** is the slower depth program for the trunks of trees, which are solid. They get it as walls do, so that a trunk does not swap while its leaves fade.
- **The pass keeps ten pictures a second from 0:20 to the end,** on the owner's word of 19:44, since the roof he showed swapped between two pictures. The first 20 s keep one every 2 s. A pass of the short replay takes about 9 GB.
- **The launch with plants, 19:59**, `logs/plants-1-20261225`, development build 3b6918e, one pass with 1,450 pictures. 3,036 models fade. 76.1 frames a second, and the draws took 6.67 ms against 6.50 without any fade.
- **The owner still saw it all pop.** "done. popins were still visbile." and at 20:09 "no plants or shadows faded either. We must really consider making the fade global for all objects and properly blending? Has this turned into a monkey patch of house applied to other objects?"
- **He was right about the houses.** The roof of BUG-036 goes from a brightness of 52 to 76 between the pictures of 35.5 and 35.6 s, with the fade on. A thing that stands once is drawn by `0x2131DA0`, called at `0x212C87C` and `0x212D418`. Its step is picked at `0x213B4E0` by distance alone, and the width is never read. 231 of the 348 building models over 8 m that change are placed only so. This was noted on the 25th as the way of things that move, and that was wrong.
- **The plants' blend works and is too short to see.** In the village frame on the bench the grass of the next step comes in as a pattern of dropped pixels. At 100 km/h the 5 m that grass fades over take 0.18 s. Over thousands of looks at things near their swap the pictures with and without the fade do not differ by more than their noise, `logs/tools/didfade.py`.
- **What replaces this is BUILD-042,** one fade for all by time, a draft that waits for the owner's word.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | What the game draws while a pipeline is missing, where a solid material's opacity is written, and the depth program tried outside of the game | | agent | done |
| 3 | The rule, the width and the distance, tests first | | agent | done |
| 4 | The answer for the switch, model by model, tests first | | agent | done |
| 5 | The replays without and with it, for the cost and the pictures | | agent | pending |
| 6 | The docs and the gates green | | agent | pending |
| 7 | The owner's drive | | agent | pending |
| 8 | Everything solid fades, at each swap and where it appears, tests first | | agent | done |
| 9 | A pass with ten pictures a second from start to end, to see the fades themselves, the house of BUG-036 among them | | agent | pending |
| 10 | Grass, trees, hedges and shrubs fade too, tests first | | agent | done |

