---
name: how-games-hide-a-model-that-changes-its-detail
kind: doc
description: what papers and other games do so that nobody sees a model swap, and what of it a mod can use, read on 2026-12-25 for the houses
updated: 2026-12-25
links: [bugs/BUG-031-houses-jump-to-a-finer-detail-with-no-blending-as-one-comes-closer.md, build-specs/BUILD-041-a-house-fades-into-its-far-picture-instead-of-swapping-in-one-frame.md]
author: ecstra
editor: ecstra
---

Asked by the owner on 2026-12-25 at 17:10, "Is there a better method? any research papers? what do other games do that excellently hide popin?"

## The answer

A fade between the two models, one at a time, is what the literature recommends and what most engines ship. The game already has that fade for its plants, in the right order. The ways that beat it need models built anew, which a mod cannot ship.

## What each source says

- **Unpopping, Giegl and Wimmer, TU Wien, 2007.** Read whole. The new model fades in over the old one, which stays solid. Once it is whole the roles change and the old one fades out over the new. So one of the two is solid at every moment and nothing shines through. "A very short transition phase (below one second) is sufficient to eliminate popping." It is by their own eyes, with no study of viewers. https://www.cg.tuwien.ac.at/research/publications/2007/GIEGL-2007-UNP/GIEGL-2007-UNP-Preprint.pdf
- **The same paper on swapping farther away.** "Late switching is not a practical approach." The cost grows with the square of the distance, and the eye notices even a small sudden change.
- **Nanite in Unreal, Karis, SIGGRAPH 2021.** It picks its detail so finely that a change is under one pixel, and the temporal filter smooths the rest. It needs its own model format and its own rasteriser. For its far pictures the talk says the switch "can sometimes be noticed as a pop". https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf
- **Horizon Zero Dawn, Guerrilla, 2017.** Its culling on the card keeps a fade state for each object, made of this frame's result and the last frame's value, for the player's camera alone. How it draws the fade is not in the talk. https://www.guerrilla-games.com/media/News/Files/GCAP2017_DecimaVisibility.pdf
- **Forza Horizon 6, Playground Games, 2026.** Buildings far away are lighter models with their materials projected onto them, whole city parts are merged, and far trees are impostors. That is the same kind of painted house this game has. It says that the "stability of transitions" had to hold up at speed, and not how they are drawn. https://www.simplygon.com/blog/f2a10dde-4ca7-44e1-9ee3-eaa8286f4d4e
- **Unity, Unreal, Godot, Cesium.** All offer a fade that drops pixels by a pattern. Cesium's takes half a second by default. https://cesium.com/blog/2022/10/20/smoother-lod-transitions-in-cesium-for-unreal/
- **Simplygon's tests on speed and motion.** One person's look at five models. A swap on a moving model could come 2 to 4 times closer before it was seen. https://simplygon.com/posts/11f00494-a699-4f41-a5f1-33b17b3e19ab/
- **RiLoD, 2025.** Impostors that take new light and change detail smoothly. 23 to 45 MB for one object in its table, timed on an RTX 4090. Too large for 6 GB cards. https://cuteloong.github.io/assets/files/rilod25.pdf

## The pattern of the fade

- The game drops pixels by a 4 by 4 pattern that moves each frame, 16 steps.
- The sources do not agree on a moving one. Unity keeps it still, since moving it "confuses the TAA". Unreal's moves.
- NVIDIA's guide for DLSS 310.5 has no word on such patterns, searched whole. So it is judged by the game's own pictures.
- NVIDIA's spatiotemporal blue noise settles faster than blue noise made anew each frame. It was not compared with the game's kind of pattern. A mask is 64 KB. It stays as the way out should the pattern show. https://arxiv.org/abs/2112.09629

## Not found

- How The Witcher 3, Red Dead Redemption 2, Gran Turismo or Forza draw the change itself.
- A study of viewers that compares the kinds of fade. Schwarz and Stamminger, 2009, predict when a pop is seen, and only the abstract could be read.
- Scherzer and Wimmer's paper of 2008, whose file came damaged.
