---
name: BUG-032-light-and-shadow-on-trees-and-houses-change-in-steps-as-one-comes-closer
kind: bug
description: far trees are flat pictures with a material of their own that turn into real trees at 317 to 636 m, and the sun's shadows come in three zones that end at 65, 179 and 650 m, so the shading changes several times on the way in
updated: 2026-12-25
links: [bugs/BUG-008-textures-sharpen-late-and-shift-sideways-in-free-roam.md, docs/research/lighter-content-through-the-package.md]
author: ecstra
editor: ecstra
status: open
severity: bug
area: render
reported: 2026-12-25
---

## Problem

The owner on 2026-12-25 at 10:04. "It seems that houses lighting and shading (same with trees) might be popping in as well as i get closer (quite obvious with trees since there are a lot)." On 2026-12-22 at 21:17 he had said it of the base game too, BUG-008. "Shadows and lighting in the distant is the biggest popin that I can see but that existed in base game as well."

## Evidence

Read from the frame of free roam captured on 2026-12-22 and from the game's mesh files, `logs/tools/pop_trees2.py` and `pop_light.py`. The distances are the captured frame's, and other settings move them.

- **A far tree is a flat picture.** It has 16 to 40 triangles and a material of its own, a billboard, and turns into a tree of 1,300 to 2,700 triangles with the leaves' material at 317 to 636 m, over a blend of 10 to 30 m. In 59 of the 62 tree meshes the material changes at a switch. Two more switches follow at about 110 to 150 and 25 to 67 m.
- **The sun's shadows come in three zones** that end at 65, 179 and 650 m. Each has a map of 1,024 by 1,024 texels, so one texel is about 0.13, 0.35 and 1.3 m wide. Shadows get about three times finer at each border. The game gives the first two a blend and the last one none.
- **Beyond 650 m there is no sun shadow**, the game's `FarShadowCutoff`. So a forest there is lit as if nothing stood in the sun's way.
- The change from picture to tree and the start of the shadows lie in the same stretch, so a forest changes its shading twice within a few hundred metres.
- Not looked at: the light from the sky and the surroundings, which comes from volumes of stored light, and how a billboard is lit in its shader.
- No single switch was seen in a picture, since the replay's are 2 s apart.
- **The plants' own fades are short or missing.** Read from the files of the Eifel and the common assets on 2026-12-25, `logs/tools/plants.py`, distances in the picture. Grass swaps at 18 m in the middle over 0.5 m to each side, and 101 of its 229 swaps have no fade at all. Trees swap at 137 m in the middle over 5 m, and 40 of 177 have none. Garden hedges and the like swap at 22 m with none in all 12, and all 13 end with none.
- Where they end, most plants fade already, grass over 15 m and trees over 30, and 23 of 70 trees do not.
- The owner on 2026-12-25 at 19:29, after two passes of the short replay. "shadows are still popping in, same with lighting." and "Some items are still popping in tho (some grass and stuff, perhaps apply the same fade to EVERYTHING?)". At 19:18 he had asked "Can we apply the same to lighting and shadows?"

## Cause

The distances above are the game's own choice, to save work. Nothing is broken in what was read.

## Fix

None yet. Finer or farther shadows and later pictures cost frame time in the forests, which are the slowest places already. A longer blend from picture to tree and between the shadow zones would cost less, and neither was tried. A setting the player can change in the menu is no fix, by the project's rules.

The game has three options of its own for this, all off in the drives of 2026-12-25. `experimentalStableLod` keeps the look of trees and trackside objects the same up to a distance, 1,000 m as it stands. `experimentalStableShadows` does so for their sun shadows and needs the first. `stableShadowCascades` "spreads the shadow detail more evenly with distance and blends it more softly", on its own. The game calls the first more demanding. Its forerunner on 0.9.1 cured pop in and halved the frame rate, `docs/history/what-the-c-mod-learned-on-0-9-1.md`. On 0.10.2 the owner drove with the first two on, 2026-12-25 from 13:15:44, `logs/turns-1-20261225/`, and saw no difference in trees or shadows. The third has no row in the menu and is not tried.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | How the billboard's shader is lit against the tree's, and what the stored light does with distance | | agent | pending |
| 2 | What a longer blend costs in the bench's captured frames | | agent | pending |
| 3 | A fix spec for the owner's ack | | agent | pending |
| 4 | A drive with the game's own stable options off and on, what each cures and costs | | agent | done |
| 5 | Longer fades for grass, trees and hedges as BUILD-041 has them for solid things, and what they cost in the forests | | agent | pending |

