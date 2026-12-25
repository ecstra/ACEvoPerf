---
name: how-a-model-steps-through-its-detail
kind: doc
description: where the game keeps a model's steps of detail, how it fades between two of them, how a draw gets its program and pipeline, and what the mod does so that solid models fade, read on 0.10.2
updated: 2026-12-25
links: [bugs/BUG-031-houses-jump-to-a-finer-detail-with-no-blending-as-one-comes-closer.md, build-specs/BUILD-041-a-house-fades-into-its-far-picture-instead-of-swapping-in-one-frame.md, docs/systems/shaders-and-pipelines.md]
author: ecstra
editor: ecstra
---

Read from the exe of 0.10.2 on 2026-12-25 for BUG-031. `logs/tools/exe_fd.py`, `exe_callh.py`, `exe_frag.py` and `exe_strx.py` find these places again in a new build.

## A model in memory

- `0x20C8040` makes a model from its file, and `0x20CAA00` each of its steps. The last thing the loader does with all steps in place is the call at `0x20C896B`.
- In a model, the path at `+0x10`, a `std::wstring`, the kind at `+0x30`, how far it is drawn at `+0x3C`, over what it fades past that at `+0x40`, its box at `+0x60` and the list of its steps at `+0xF8`. Kind 0 is a thing that stands around, 1 a tree, 2 grass and low plants, 3 a car far away, 4 a person, 5 a car, 6 the ground and roads, 7 a sign that turns to the camera and 8 a shrub, as the files use them.
- A step has 0x188 bytes, with the distance it starts at in `+0x64`, the width it fades over in `+0x68` and the list of its parts at `+0x88`.
- A part has 0x28 bytes, with its corners at `+0x08` and its material at `+0x10`.

## The fade between two steps

- `0x212A650` copies distances and widths into the record of an object, and `0x21392E0` packs that for the card. The sun's shadow gets a width of 0.
- The culling shader draws the coarser step from its width in front of the swap on, and the finer one until its width behind it. The coarser one fades in over the first half, while the finer one is whole. In the second half it is the other way round. So one of the two is whole at any time. That holds where two fades overlap as well, since a step is whole from its own distance to the next one's.
- Past a model's end the last step fades out over the model's own width, `ditheredLodOut` in its file. `0x212A9F2` copies it, and the culling on the processor lets the model stand that much longer, `0x212A85D`, in the passes that hide things behind others. In the rest, `0x212AAC9`, it goes at its end at once.
- The distances in a file are stretched by a scale, 1.82 in the frame of 2026-12-22, whose camera has the same zoom as a replay from behind the car. 1.82 is 100 by 55, the zoom in degrees, so it may follow from that, which is not read. The widths are metres as they stand.
- A thing that stands once goes by `0x2131DA0`, called at `0x212C87C` and `0x212D418`, and so do 231 of the 348 building models over 8 m that change. Its step is picked at `0x213B4E0` by distance alone, with no width, so it never fades by itself. The distance is to the ball around its box and not to the middle, `0x212C44D`, against the file's times the view's scale at `+0x218` and the kind's at `+0x228`. Its place holds the distance at `+0xB0`. The function draws every step from the first to the last it is handed. **It cannot fade by the game's programs.** The vertex program of a thing that stands once hands on a share of 1, and `objectData` has none, so two steps drawn together fight for each pixel. The number at `+0xB4` of its place looks like a share and is not the one the pixels are dropped by.
- A view has its camera's place at `+0x1B8` and again at `+0x1C4`, with the sign turned. The second is used with a thing's place of the frame before, and is the camera's of this frame all the same.
- An object's record also has a moment it appeared at and a time it appears over, and the culling shader fades it in by them. Who fills them in is not read yet.
- The share goes to the pixels as `TRANSITION_FACTOR`. The program of the depth pass drops pixels by it in a 4 by 4 pattern that moves each frame, `ditherTemporalOffset`. The main pass draws only where the depth is equal, so it follows by itself.

## How a draw gets its program

- `0x2130700` makes the draws of an object that is drawn in many places, and `0x2131DA0` the ones of a single one. Both have `0x213B200` pick the program into the draw's key.
- In the key, bits 0 to 2 say how the material blends, 0 for solid and 4 for one that drops pixels, and bits 21 to 27 name the program. A solid material gets no program that drops pixels, so it ignores its share.
- A material's switch `dithering`, `+0x94`, gives it such a program. It also has the program drop pixels by the ghost car's share, which is 0 for a wall, so the whole wall is gone.
- `0x1FEEB00` records the draws of a pass. For a draw that drops pixels it hands over the material's values. A scale at `+0xC8` and a cutoff at `+0xCC` of 0 are taken as 1 and 0.05. A material made of layers, `+0x2C8`, has its cutoff at `+0xB0`. `UberMaterial`, `UberBiplanarMaterial` and `StaticRoad` are such, so nearly all of the world is.
- Which program a number stands for is at `0x1FAD021`. 11 is the solid one of a thing that stands still and 0 of one that moves. 9 and 10 drop pixels on what stands still, 7 and 8 on what moves, and 2 and 1 do so for layers. 3 has all the layers and no share, so it does not fade. 5 and 6 are the ones of the sun's shadow for what has holes, and they have no share either, so a shadow cannot fade by the game's own programs.
- The programs 9 and 10 and one of the two forms of 2 read `isOpaque` among the material's values, which the game sets for a solid one, and then leave the texture out. The others go by scale and cutoff alone.
- `0x1FC9280` finds the pipeline of a key. Where there is none yet it asks for it and answers 0, and the draw is left out.

## What the mod does

- `acevo-model-fades` says which changes can fade, `rule.rs`, and over what stretch, `stretch.rs`. `model_fades` in `acevo-hook` does it.
- The stretch is what the camera covers in half a second, a half to each side of the change and half the way to it at the most. The camera's speed comes from where the scene's camera stands at each frame's start, evened out over some frames. So a change takes as long at any speed, and one at rest leaves nothing half way.
- At the loader's last call each change of a model that can fade gets a width of 0.01 m as a mark, the end among them. Left out are people, cars, the ground, and changes with nothing but glass or paint on both sides. The solid materials beside a marked change get a scale of 2 and a cutoff of -1, with which the texture's fourth channel has no say. The cutoff goes to both of its places. For a solid material nothing else reads them.
- For a thing in many places the mod lets the game fill the record and then puts the frame's own widths where the marks are, `record.rs`. A longer width of the file stays. An end fades in front of its place, since the processor lets go of the thing right there.
- For a thing that stands once the mod has the game draw it as it is and then once more with the step beside it, its share and constants of its own, `single.rs`. Where the game went by other distances than the ones worked out, it is drawn as it is.
- At the picking, a solid draw of a marked step, of the one in front of it, or of the last one of a model whose end is marked, is picked as one that drops pixels. Passes for the sun's shadow and the picture itself are left alone.
- At the finding, the solid pipeline stands in until the one that fades is built.
- `pipeline.library` keeps the keys of pipelines first built in play, so from the second launch on the new ones should be built while the game loads. Seen on 2026-12-25, 244 stand ins in the first launch with a new kind and none in the next.
