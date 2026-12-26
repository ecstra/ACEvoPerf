---
name: how-the-game-draws-several-views-and-smooths-edges
kind: doc
description: the views of a headset and of several screens in one depth, both eyes at once, the samples of MSAA and where a pass of few draws goes, as read from 0.10.2
updated: 2026-12-26
links: [build-specs/BUILD-052-hidden-triangles-are-left-out-with-msaa-in-vr-and-on-several-screens.md, docs/systems/shaders-and-pipelines.md]
author: ecstra
editor: ecstra
---

Read from the exe of 0.10.2 on 2026-12-26, in part held against captured frames. The view of a headset was seen running on 2026-12-26 at 21:07, two pictures of 721 and 722 by 812 pixels side by side in one depth of 1443 by 812, `logs/vr-1-20261226`. Three screens were seen at 21:31, three pictures of 481 by 812 pixels that join into one wide one, `logs/triple-1-20261226`. Four views were seen at 21:47, and the two that show the middle of the picture stay black on a normal screen, with every fix of the mod left out too, `logs/quad-2-20261226`. Why was not looked into.

## The views

- The renderer holds how many views a frame has at `+0x1D6104`, 0 for one, 1 for a headset, 2 for three screens and 3 for the four views of some headsets. The views are one more than that number, `0x20051D0`.
- The engine's flags `stereo`, `triple` and `quad` ask for them on a normal screen, and `ipd_mm` sets how far apart the eyes are. The window takes them over at `0x1F152C7`, as it is made. The game's command line does not pass them on, as it passes none of its flags, and the copy is made at the start of the window's constructor, seconds before the game first calls the mod. Setting the flags there did nothing in the launch of 2026-12-26 at 20:54. So a test build sets the window's own bytes, `+0x288`, `+0x289` and `+0x28A`, right before each renderer is made from it, at `0x8FC388`. The same making stands at `0x8F75FF` too, in a function nothing calls, and a launch at 20:58 was lost on that. The renderer works its mode out at `0x1F74487`, one view where the byte at the app's `+0x750` is set.
- The mode is worked out anew in each frame, `0x1FA3B3D`. Where the number at `+0x180` of what the app holds at `+0x650` is 2, there is one view whatever the switches say, and three screens are drawn in some states of the game alone, `0x1FA7550`. So a menu or the garage may show one picture where a drive shows more.
- Three screens are a setting for players too, `triple_screen` with its width, distance, angle and bezel. The renderer takes the mode at `0x1F744F6` as it is made, from the settings and from the window. The game writes all of them into its log under `Video Settings`, with `is_triple`, `is_stereo`, `quad_views_active` and `single_pass_stereo`.
- All views lie side by side in one depth texture, at the renderer's `+0x8798`. The places are set by `0x20017F0` for a headset and by `0x2003570` for screens.
- The passes are set up in `0x1FBCD40`. Each view has its depth of still things, kind 0, its depth of moving ones, kind 1, and its pass for flags, kind 0x10, one view after the other. After all of them each view has its main pass, kind 10, and what follows that.
- A pass has its viewport at `+0xA54`, its part of the picture at `+0xA6C`, left, top, right and bottom, the mode at `+0xAC8` and the number of its view at `+0xACC`.
- With more than one view the game hides nothing by the depth of the frame before, `0x1FA4CB1`. So it draws more in VR than on one screen, for each eye.

## Both eyes in one pass

- The setting `single_pass_stereo` of the VR settings, off by default, stands at the renderer's `+0x1D60A2`. The game takes it for a headset, and for four views in pairs, where the card lets a vertex shader pick the viewport, `0x1FFB790`.
- Such a pass has a byte at `+0xB25`, set at `0x2003213`, and its part of the picture is that of both eyes. The recording halves it into two viewports at `0x1FEED39`.
- Each thing is drawn twice. The card's own count of things is taken times two, by `stereoInstanceMultiplier` at 160 of an entry of `InstanceVisibilityFinalizeDrawCommands`. The list of things steps on with every second one, `0x1FABF05`. The lowest bit of the instance's number picks the eye, 0 for the left.
- The left eye has `view` at 80 and `projection` at 208 of `renderPassData`, the right one `viewRight` at 1,696 and `projectionRight` at 1,760.
- Some materials have no shader for both eyes. The key of a pipeline has bit 40 where it draws each eye, set at `0x2131673`, and only those have the count times two. The recording finds a pipeline by its key in a table at `0x1FC9280`, where the key lies 8 bytes before the pipeline.

## Several samples

- With MSAA the texture `msaaDepth` has 2, 4 or 8 samples a pixel. All depth passes and the main pass draw into it. It is there without MSAA too, with one sample.
- Direct3D copies a depth only as a whole, and never one with several samples. A shader can read both.
- Leaves are cut out by their samples. The key of a pipeline has how in its lowest three bits, 2 for this way, and the kind of pass in the seven from bit 21 on, `0x1FABAA8` and `0x1FAD021`. The kinds 7 to 10 are depth passes whose pixel shader writes `SV_Coverage` and turns those samples by a hash of `SV_PrimitiveID` and the pixel, where the frame's `alphaToCoverageRotateSamples` at 284 is set, `0x1FAD0E0`. So a leaf drawn under another number covers other samples, as many of them, and one whose number changes from frame to frame flickers. The main pass draws where the depth is equal and follows.

## A pass of few draws

- `0x1FEC930` records a pass. First the card works out what it draws and how many of each, in the list the pass is given. One of 512 draws or more is then cut into two to four pieces, each with a list of its own. One of fewer goes into the same list right behind that work, which `0x1FEE0A5` decides.
- A frame has 48 lists for the pieces, made at `0x1FD692E`. Once they are gone a pass is not cut, however long it is. The depth, main, shadow and mirror passes of one view have 16 to 28 lists in the captured frames, the ones of uncut passes among them, so three or four views may run out. Both eyes of a headset took up to 34 for the pieces alone in the owner's run of 2026-12-26, so the mod has each renderer make 96. The mod's log counts the depth passes with no list of their own.
- So nothing of the mod's can go between that work and the draws of a small pass. On low settings the depth passes are small ones.
