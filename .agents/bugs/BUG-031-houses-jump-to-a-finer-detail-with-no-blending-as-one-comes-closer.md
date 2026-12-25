---
name: BUG-031-houses-jump-to-a-finer-detail-with-no-blending-as-one-comes-closer
kind: bug
description: 23 house models swap all their walls and roof for one painted picture at 36 to 64 m, which changes nearly the whole house in one frame, and other parts of houses swap their model at 9 to 273 m with smaller changes, and the game blends none of it
updated: 2026-12-25
links: [bugs/BUG-028-cars-and-houses-flash-in-other-places-more-often-after-a-graphics-change-and-at-low-frame-rates.md, docs/research/free-roam-frame-capture-2026-12-22.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-25
---

## Problem

The owner on 2026-12-25 at 09:35. "clarity pop-in (houses pop in random detail when closer, easily seen in the replays screenshots)". At 10:04. "Did you find the house calrity jumps? ... (not mod issue, happens in the game itself somehow)."

## Evidence

- Read from a frame of free roam captured on 2026-12-22 and from the game's mesh files, `logs/tools/pop_lodpop.py`. The distances are the ones in the files times 1.82, which the captured frame has for the main view. It is taken to come from the view distance settings and the lens, which was not checked.
- All 370 buildings of that frame have a blend of 0 m at every switch. Grass has 1 to 5 m and trees 1.5 to 30 m, so the game can blend.
- Of the house meshes in the files 356 have more than one detail step. The first switch comes at 9 to 91 m, 45 m in the middle, and more follow at 64, 91, 136, 182 and 273 m. A step farther away keeps 44 of 100 triangles in the middle.
- In 80 of the 356 the materials change at a switch too, so the surface itself looks different.
- **Why it looks random.** A house is made of several meshes and each has distances of its own, 3 different ones in the middle and up to 14 in one folder of parts. So its parts jump one after the other.
- **Not late loading**, as far as looked at. None of the buildings in view missed a step it should have shown, and in the drives of 2026-12-25 no more than one model at a time was short of what it wanted.
- The replay's pictures are 2 s apart, so they show houses before and after a switch and not the switch.
- **The big jump is 23 whole house models.** Each swaps all its wall and roof materials for one painted picture of the house, a material named `..._lod`, at 36 to 64 m. Both steps of 228 of the 356 meshes were drawn at the distance of their switch, `logs/tools/house_housejump.py` and `house_hjrest.py`. In those 23 the switch changes 97 of 100 pixels of the house in the middle, about 70,000 pixels at 1080 lines. In the 500 other switches it changes 4 of 100 in the middle and about 470 pixels, and 9 of the 500 change over 10,000. A pixel counts as changed where the outline, the material or the slope by over 15 degrees differs. Colours were not compared.
- **Where they stand.** 1,442 places in the towns of the Eifel, read from the scene files, `house_townhouses.py`. 45 of the 51 that the captured frame holds lie within 1 m of one of them. The usual replay of 307 s has 9 such switches in view.

## Cause

The game swaps one model for another in one frame. The culling shader takes the width of the blend from each object, `levelFadesOver` in `culling.hlsl`, and houses have none.

- **A width alone does nothing for houses.** The distance's share of a step reaches the pixels through `TRANSITION_FACTOR`, and it is the pass that lays down depth that drops pixels by it. For solid materials that pass has no pixel shader, pipeline 13627, and the main pass draws only where the depth is equal. The solid pot of `potted_plants_1` has a width of 3 m in its file and is drawn that way too.
- **The game can fade the same kind of material.** A material with `blendMode` 4, alpha test, gets a depth pass whose pixel shader drops pixels by the share, pipeline 13642, with the same vertex shader. A bicycle's chain is the one thing in that frame that uses it. The material files also have a switch `dithering`, which none of the 2,934 track materials sets.
- **What `dithering` does, read from the exe on 2026-12-25.** It lets a solid material fade. The depth pass picks its program in `0x213B200`, called at `0x2131289`. A solid material gets none that drops pixels, unless this switch is on, field 25 of the file and `+0x94` of the material in memory. With it on it gets the program that drops pixels by the share.
- **The switch alone makes a wall vanish.** That program multiplies by the material's `opacityScale`, and a solid material's file gives 0.
- **Where the distances come from.** `0x212A650` copies them from the model's steps, `0x188` bytes each from the list at `+0xF8` of the model, the distance at `+0x64` and the width at `+0x68`. `0x21392E0` packs them for the card. The shadow passes get a width of 0.
- **A rule that finds the 23.** Over half of a coarser step's triangles have a material that no finer step has. Among all models over 4 m that are no plants of their own kind it also finds 383 barriers at 80 m in the file, 9 trees kept as objects and a few others.

## Fix

BUILD-041, a fade by the game's own switch, answered model by model, at twice the distance. The ways, as far as weighed.

- **Swap those 23 farther out.** Three times farther, at 109 to 191 m, a house is a ninth of the size. In the usual replay it adds 51,000 triangles in view at most and none in most frames. Beside one of these houses, looking the way that shows the most of them, it adds 50,000 in the middle and 191,000 at worst, with nothing hidden counted off, `house_passby2.py` and `house_worst.py`. All buildings of the captured frame took 0.11 ms for 84,000 triangles in the main pass. The old mod moved all distances out and pop in stayed, `docs/research/tried-and-dropped.md`, so this alone may not be enough.
- **Fade them.** Both materials need the depth pass that drops pixels, and both models are drawn over the width. Where the game picks that pass is under Cause.
- **The game's own option.** `experimentalStableLod` in the detail settings says it keeps "the look of trees and trackside objects more stable while driving, so they change shape less often as you get closer. More demanding". It was off in the drives of 2026-12-25. By the model file's own words it keeps step 1 up to a distance the player sets, 1,000 m as it stands. Step 1 is the painted picture for these houses, so it may not help them at all. A menu option is no fix by the project's rules. The owner drove with it and `experimentalStableShadows` on, 2026-12-25 from 13:15:44, `logs/turns-1-20261225/`, and saw no difference, "Those settings did nothing". The game took them up, as its log says, and the card did 6 of 100 less work at the 27 places both rounds share. So it is no way out.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | Whether the shaders that draw houses can blend, read from the captured frame | | agent | done |
| 2 | A fix spec for the owner's ack | | agent | done |
| 3 | A drive with the game's own stable options off and on, what each cures and costs | | agent | done |
| 4 | The fade built and driven, BUILD-041 | | agent | done |
| 5 | Everything solid fades, at each swap and where it appears, if the owner wants it so | | agent | done |
| 6 | One fade by time for everything, BUILD-042 | | agent | done |
| 7 | Houses drawn by a renderer of our own, once there is one, since the game's cannot blend a thing that stands once | | agent | pending |

