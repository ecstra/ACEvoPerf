---
name: speed-beyond-the-render-frame
kind: doc
description: leads outside the GPU frame, on full grids, heat, loading, joins, stutters, memory and pacing, with how to measure each on EVO first
updated: 2026-12-22
links: [docs/research/loading-and-stutter-leads.md, docs/research/ranked-methods-for-free-roam.md, docs/research/free-roam-gpu-steps-2026-12-17.md]
author: ecstra
editor: ecstra
---

# Speed beyond the render frame

From one search on 2026-12-22 over the web, our own captures and the 0.10.2 exe. Every number of ours is from driving alone, so a full grid and online play have never been measured.

## Worth checking first

| Lead | What is known | How to check it |
|---|---|---|
| Full grids | The computer's cars run the player's full physics, by Kunos' own words. The exe keeps `cpuOccupancy` and `ai_thread_occupancy` in its runtime statistics | Log those with 1, 10 and 30 cars |
| Heat | The GPU fell from 1747 to about 1630 to 1660 MHz at its thermal limit, so cooling alone is worth about 6 percent at most. Less work per frame helps twice here | The owner's setting is Reflex On with Boost, so compare it with plain On |
| Free roam loading | Two blocks, the physics scene at 5.1 s and the world at 4.7 s, hold the game's thread for a third of a 28.8 s load | Sample the stack in those two blocks. One such look at GTA Online cut its load from 6 minutes to under 2 |
| Hitches when someone joins | Kunos fixed one in 0.5.1 that came from loading sound banks | Time bank loads, pipelines and car uploads by thread while cars join |
| NVIDIA's game filters | Their DLL ran on the game's thread at startup in nearly every logged session. On an RTX 4060 the feature cost other games 2 to 12 percent | Filters on against off. The mod could only warn |

## Smaller ones

- One free roam drive of 150 s had a single hitch over 50 ms and the Nürburgring had none. Its cause is unknown.
- Free roam commits 14 to 15 GB of memory, so a PC with 16 GB may page.
- The game has no Anti-Lag 2 string, so a mod could add AMD's latency tool.
- A wrong guess of the core count cost Cyberpunk a quarter of its speed on one CPU. The game's `Threads -` log line from other players' CPUs would show whether EVO guesses right.
- The game already presents in the fast way, so fullscreen tweaks have nothing to fix.

## Corrections to what we thought

- PresentMon's GPU busy number misleads on a stall. One 143 ms frame read as 142 ms busy where our own timer saw 19 ms of GPU work. Steady driving is still held back by the GPU, 94 to 95 percent of the time by our timer.

## Tweaks that do nothing or nearly

Unparking cores, process priority, running as administrator, registry edits for responsiveness, and turning Control Flow Guard off, which the exe is not built with.

## Sources

- The physics of the computer's cars: https://www.overtake.gg/news/watch-marco-massarutto-answers-your-ac-evo-questions-ai-career-the-pleasure-of-driving.4964/
- GTA Online's load: https://nee.lv/2021/02/28/How-I-cut-GTA-Online-loading-times-by-70/
- NVIDIA's filters: https://www.destructoid.com/nvidia-apps-in-game-overlay-may-be-taking-up-to-15-off-your-games-performance/
- Cyberpunk's thread count: https://wccftech.com/amd-ryzen-cpus-up-to-27-percent-performance-boost-cyberpunk-2077-unofficial-smt-fix/
- Frame time swings people notice: https://research.nvidia.com/publication/2024-08_variable-frame-timing-affects-perception-smoothness-first-person-gaming
- Anti-Lag 2: https://gpuopen.com/learn/integrating-amd-radeon-anti-lag-2-sdk-in-your-game/
