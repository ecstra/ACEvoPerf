---
name: BUILD-028-the-texture-pool-takes-what-the-card-has-left
kind: build-spec
description: textures get the video memory that lies free, worked out for each card at startup and at a graphics change, in place of two fifths of a remainder and at most 1,433 MB
updated: 2026-12-24
links: [bugs/BUG-002-textures-stay-blurry-in-free-roam-with-the-texture-tile-pool-full.md, docs/systems/directstorage-and-video-memory.md, docs/research/where-the-video-memory-goes-2026-12-22.md]
author: ecstra
editor: ecstra
status: acked
branch: feat/a-texture-pool-that-fits-the-card
born: 2026-12-24
---

## Goal

The game gives its textures two fifths of a remainder and never more than 1,433 MB on any card. On the 6 GB reference laptop about 1,000 MB of the budget lie free while a quarter of the textures nobody measures stay at 256 texels. A card with 8 or 24 GB is held to 1,433 MB too. After this the textures get what is really left, on every card.

## Behaviour

- The game works out its remainder at startup and at each graphics change, the budget less 800 MB for the world less what is in use beyond textures and models. It then asks for the models' share and for the textures' share. The mod answers the two apart. The rest of the sizing stays the game's own.
- **Kept free:** 3 percent of the budget, and 15 percent under Proton, where the budget is the whole card.
- **Models:** 1,200 MB, or the game's own share where that is smaller. They need less since BUILD-027.
- **Textures:** all that is left after those two, up to 3,072 MB. Where the models keep the game's own two fifths and more than that is still left, the textures get it, up to 6,144 MB, the largest size the game knows itself.
- Neither ever gets less than the game would give it, but for the models on a card where textures are short.
- The game's upper limit of 1,433 MB is lifted for that.

| Card, first row measured, the others worked out from guesses of what is in use | The game, textures and models | The mod, textures and models |
|---|---|---|
| 6 GB at 1080p | 1,224 and 1,224 MB | 1,704 and 1,200 MB |
| 6 GB at 1440p | 1,070 and 1,070 MB | 1,450 and 1,070 MB |
| 6 GB at 4K | 690 and 690 MB | 880 and 690 MB |
| 8 GB at 1440p | 1,433 and 1,900 MB | 3,072 and 1,459 MB |
| 12 GB at 1440p | 1,433 and 3,460 MB | 4,854 and 3,460 MB |
| 24 GB at 4K | 1,433 and 7,800 MB | 6,144 and 12,666 MB |

- **At a graphics change** the pool stays as it is where the size there would be room for is within a twentieth of the budget of it, 261 MB on the reference laptop. The game's own count of a renderer moves by up to 170 MB between two changes at the same setting, and a new pool has every texture load again.
- **Where a new pool has to come**, the old one makes room on the card first, so the card never holds both. The mod's own ground comes in again after it, from the first frame on (BUG-026).
- One log line at startup and at each graphics change says the budget, both sizes and what the game would have given, and one more where the pool stays.

## Edge cases

- A graphics change. The new renderer stands beside the old one for about half a second and takes some 700 MB more. With the larger pool that goes past the budget for that moment, 5,440 of 5,100 MB on the reference laptop. The proof looks at the frame rate before and after it.
- A graphics change that cannot be read, or not whole. Both keep what they have. Where the new renderer takes all that was left and more, as 4K on a 6 GB card, the game reads 0. Then what is left is at most what the startup leaves beside so large a renderer, which can shrink the pool and never grows it.
- A smaller picture than the one at startup. The pool grows back to the size of the startup and no further, since what a smaller renderer leaves was never measured. The next launch has it.
- A budget that is already small at startup, since another program holds video memory. The sizes follow the budget the game sees then.
- A budget that falls while playing. The pool keeps its size, as the game's own does. Up to 97 percent of the budget the frame rate did not change. Past it Windows moves memory out of the card, so one line in the log says it when the game has been over its budget for 10 s.
- A remainder that is very small. The game's own answer stands, which is at least 512 MB for textures.
- A budget or a remainder that cannot be read. The game's own answer stands, with one line.
- The size set by hand in the game's settings file. The mod's own answer holds, which is at least as large as the smallest of those and fits the card.
- The car selection page, which fills 280 MB of the pool until the game is quit, BUG-022. The larger pool takes it with less harm.
- NVIDIA, AMD and Intel. The budget comes from Windows in the same way on each.
- A race track. It runs on the same pools, sized at startup.
- A game build whose places or bytes differ. The game's own sizing stands, with one line.

## Out of scope

- A pool of several heaps that grows and shrinks while driving.
- The car pictures of BUG-022, the player's own car and the pieces the card writes to. Each leaves more for this pool by itself.

## Decisions

- **Is this the best method?** The size was measured on 2026-12-24, one round of the same replay for each, with the pool set through the development build.

| Pool | Budget in use, average and most | Frame rate, slowest of 100 | Work of the card a frame | Pixels short | Unreported textures at 1,024 texels or more |
|---|---|---|---|---|---|
| 1,224 MB, `pieces-1` | 80 and 83 percent | 72.0 and 47.9 | 23.65 million cycles | 2.6 of 100 | 14 of 100 |
| 1,792 MB, `pool-1792` | 91 and 92 percent | 72.2 and 46.8 | 23.64 | 1.1 of 100 | 41 of 100 |
| 2,048 MB, `pool-2048` | 95 and 97 percent | 71.0 and 46.8 | 23.53 | 1.0 of 100 | 42 of 100 |

- So the card is no slower up to 97 percent, and nearly all of the gain is there at 91. The last 1.2 frames went with a hotter card at a lower clock. The 8.5 ms a frame that a pool of 1,280 MB cost on 2026-12-13 did not come back. What caused it then is not known.
- One larger size for all was weighed. It would be too much for a 6 GB card at 4K and too little for a 12 GB one.
- Lifting the limit alone was weighed. It helps from 8 GB on and gives a 6 GB card nothing, since two fifths of its remainder are below the limit.
- Several heaps that come and go were weighed. They would follow a budget that falls. The game hands its tiles out all over the pool, so giving a heap back means moving or dropping the textures in it first. That is a large change for a case the game does not handle today either.
- The game's own remaking of the pool while it runs was weighed for that case. It drops and loads every texture again, which shows. It stays a way out if players run over their budget.
- **Three ways to make a new pool** were measured on 2026-12-24 with the game closed, on 32 percent of the budget beside other memory of 60 percent.

| Way | RTX 3060 Laptop, time and most in use | Radeon of the same laptop, a pool of 1 GB beside 1 GB |
|---|---|---|
| The game's, the new one and then the old one freed | 183 to 256 ms, 122 percent | 124 ms, 3,020 MB |
| The old one freed first | 177 ms, 92 percent | 109 ms, 2,060 MB |
| The old one evicted first, `ID3D12Device::Evict` | 184 ms, 92 percent | 111 ms, 2,060 MB |

- Evicting is the one taken. It costs the same as freeing first, and the old pool's object stays where a loading thread may look for it, while freeing first leaves nothing there for as long as the new one is made. Under Proton evicting does nothing, as far as is known, so there the game's own way stays, with 15 percent kept free.
- Loading less after a new pool, so a smaller one does not run over, was weighed and is not needed. The game itself starts nearly every texture over at its coarsest level, the byte at `+0x178`, 6,408 tiles or 400 MB in the snapshot of 2026-12-22. The freeze of that day after a pool of 586 MB fits the ground's whole squares, which wait for room since then.
- Both cards made a heap of 6,144 MB in one piece, the largest pool there is.
- **The weakest point** is the moment of a graphics change, when the old renderer and the new one are both there. That goes 7 percent past the budget on the reference laptop for half a second, and more at a larger picture. **The second launch showed that it does harm**, see Changes. Freeing the old renderer earlier hung the card before (BUG-006).

## Proof

- Tests of the rule over budgets from 4 to 24 GB and small and unreadable remainders, one table of inputs and answers, and that no answer is below the game's own but for the models' as said.
- `brain gates` green.
- A pass of the replay, a drive in free roam with two graphics changes and the same stretch before and after them, the car selection page and a race with many cars. The frame rate stays as it is, no model waits for room, and the pixels short stay near 1 of 100.
- What only other machines can show is a card of 4, 8 GB or more, AMD and Intel, and Proton, TODO-018.

## Changes

- 2026-12-24, 19:42 to 19:56, the first launch, `logs/pool-fit-1-20261224/`. **Not ready to merge.** The pool came to 1,699 MB as planned and the replay ran at 71.7 fps with 0.8 of 100 pixels short, against 72.0 and 2.6. Then two graphics changes in free roam.

| | Pool | Most in use of the budget | Free roam |
|---|---|---|---|
| Before | 1,699 MB | 92 percent | 66.6 fps, slowest of 100 at 37.5 |
| DLSS to Quality | kept | 107 percent, for half a second | 66.1 fps, slowest of 100 at 33.6 |
| DLSS back to Ultra Quality | remade at 1,570 MB | 124 percent, 6,243 MB, for 1.3 s | 57.7 fps, slowest of 100 at 27.8, the ground gone in places |

- The remaking is the trouble. The game's count of a renderer moves by 129 MB between two changes at the same setting, which two fifths turned into 52 MB, below the 100 MB the game overlooks. The mod hands on all of it, so the game remade the pool for nothing.
- While it does, the new heap is made before the old one is freed, `0x1EB02F0`, so both are there at once. The drop to 57.7 fps came after that and not after the change that kept the pool. The owner drove the same road from one roundabout to the other and back each time, and changed the setting at the same spot, so the drop is real.
- The card's work a frame was 23.8 million cycles before, 22.9 at Quality and 29.4 falling to 26.3 after the new pool. Shadows took up to 2.9 times as much and objects 1.2 to 1.4 times. Memory moved off the card would do that, and so might the ground that was gone. Which of the two it was is not known, and both are dealt with.
- The ground went since the mod does not notice a remade pool, BUG-026. That fault is older and in the merged version.
- Models used up to 1,053 MB of their 1,100, so 1,100 is too tight.
- What changes in the plan, built the same evening on the owner's "Build the fixes. We really need to make our fixes bulletproof." A graphics change keeps the pool where the new size is close to it. A new pool has the old one make room first. The mod forgets its blocks of ground at a new pool and brings them in again. Models get 1,200 MB, and 3 percent of the budget stays free, which leaves the textures at about 1,700 MB on the reference laptop. Behaviour, Edge cases and Decisions say it as it is now.
- The second launch has to show three things. The frame rate and the card's work on the same road stay the same through DLSS to Quality and back, with the pool kept both times. Supersampling at 150 percent makes a new pool, with no more than the renderers' moment past the budget and the ground whole after it. Back at the first settings the pool, the ground and the frame rate are what they were.
- 2026-12-24, 20:26 to 20:33, the second launch, `logs/pool-fit-2-20261224/`. **Not ready to merge.** The pool stayed at 1,704 MB through both changes, nothing was made anew and the ground was whole. The owner quit after the third drive. "FPS was already too low this time. It never reached 80-90 like it usually does with the previous mod on", "When i switched to quality, it dropped FPS", "it stuttered and stuttered every few seconds and every stutter shifted the textures side to side before settling".

| The same road | Frame rate, slowest of 100 | Work of the card a frame | Frames over 50 ms |
|---|---|---|---|
| Ultra Quality | 64.1 and 33.4 fps | 24.2 million cycles | 0 of 6,406 |
| Quality | 63.0 and 29.4 | 22.9 | 3 of 6,857 |
| Ultra Quality again | 53.9 and 8.1 | 28.9 | 38 of 3,654 |

- In the third drive the card stood still for 160 to 196 ms about every 4.9 s, each time in another step of the frame. So it is nothing the game draws. It fits Windows moving memory, 1,704 MB at 9 to 10 GB a second, which is not proven.
- Both changes went past the budget, 5,384 and 5,386 MB of 5,103 and 5,121. In both launches with the larger pool the card did more work after the second change. In the launches with 1,224 MB, `order-3` and `pieces-1`, two graphics changes among them, no second was past the budget.
- **What going past it does** was played with a small program and the game closed, `logs/tools/over-the-budget-measure.rs`, the same sizes in the same order. With the old renderer still there 6 of the 10 pieces of the new one lay off the card, read at 6 GB a second in place of 118. There they came back once the old one was gone, within 12 s, and the stops of 5 s did not show.
- With the old renderer's pieces evicted before the new one is made the program never went past 91 percent, and every piece stayed on the card.
- At the places both drives share the first drive had 63.5 fps, where the 1,699 MB launch had 66.2, `order-3` 66.5 and `pieces-1` 67.9 against 64.2. The card's work was the same, and it waited 1.7 ms a frame in place of 1.0. Why is not known. This launch went into free roam at once, the others played the replay before. What the recorders of the development build cost is not measured.
- The owner at 20:46 on the 80 fps: "my nvidia overlay did on the version right after shared box". The launch with the shared blocks, `pieces-1`, has seconds of up to 83 fps in free roam, 5 of 272 at 80 or more, at 66.7 on average. In its race at the Red Bull Ring it had 86.4 on average, with 179 of 212 seconds at 80 or more. The first drive of the second launch had 77 in its best second. Every launch of that afternoon was a development build, so the recorders do not tell the two apart.
- **Two ways from here**, the owner's to choose. Keep the room for a second renderer free, which holds the reference laptop at about the 1,224 MB it has, gives cards from 8 GB on more than the game's 1,433 MB, and passes on each MB the next steps of the memory work win. Or evict the old renderer before the new one is made, which lets the pool be as large as planned. That puts the new renderer into the memory the old one just gave up, as the change behind BUG-006 did, which hung the whole machine, so it takes tries with leaving fullscreen. It also leaves less room for other programs, TODO-021.
- **Set aside on the owner's word at 20:46.** "if you think were not ready for the bigger box yet, go back to the shared box version? And then we can choose our path from there?" The game folder has the player build of BUILD-027, and none of this branch is in `0.5`. The branch stays, with the fix of BUG-026 in a commit of its own, 0e1f914.
- The menu showed its pictures empty for a while right after the replay. The showroom loaded as fast as in the launch before, the pool was half empty and the pictures had their tiles within a second. No cause was found in this version.

## Steps

| # | Step | Points at | By | Status |
|---|---|---|---|---|
| 1 | The spec and the owner's ack | | agent | done |
| 2 | The two answers and the limit in the game, with their places and bytes | | agent | done |
| 3 | The rule, with its tests | | agent | done |
| 4 | The log lines, the watch over the budget and the models' use in the recorder | | agent | done |
| 5 | The docs and BUG-002 | | agent | done |
| 6 | The gates green | | agent | done |
| 7 | The owner's pass, drive and race | | agent | pending |

