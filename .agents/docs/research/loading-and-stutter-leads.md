---
name: loading-and-stutter-leads
kind: doc
description: what could shorten the startup wait and loads and remove hitches during play on 0.10.1, ranked, from the 2026-12-16 research
updated: 2026-12-16
links: [docs/systems/shaders-and-pipelines.md, docs/research/performance-leads-on-0-10-1.md, docs/research/video-memory-practices-for-4-to-6-gb-cards.md]
author: ecstra
editor: ecstra
---

# Loading and stutter leads

From two research passes on 2026-12-16, with reads of the 0.10.1 exe and logs and no launch. Free roam on the reference machine is GPU bound, so fixes on the CPU side lift the 1 percent lows and the hitches, and on a laptop they can hand power to the GPU. None is proven by a launch yet.

## Seen in the game

- The game loads `DINPUT8`, `XINPUT1_4` and `HID` and creates four XInput slots, all empty on the reference machine.
- It imports `SetThreadAffinityMask`, `SetProcessAffinityMask`, `SwitchToThread` and `timeBeginPeriod`, and logs `Threads - Render: 5 - Physics: 6 - Loading: 3` on 16 logical CPUs.
- The startup preload is the driver building pipelines, and 14 more were first built during play in one evening, as `docs/systems/shaders-and-pipelines.md` says.
- `OptickCore.dll` ships but nothing loads it, and the exe's debug symbols do not ship.
- On 2026-12-22, session `verify-7-room-stock-20261222`, leaving free roam froze the picture for 3.4 s. The loading screen of the second visit then stood still for 7 s, with the graphics card idle and the texture pool almost empty, right after the physics had loaded its collision shapes. The whole load took 22 s, as on the first visit.

## Loading, ranked

1. **Build the pipelines on worker threads while the menu shows.** Record every pipeline the game creates with its shader bytes. On the next launch the game preloads a trimmed list or none, since `enable_pso_cache` off left a 0.1 s gap, while the mod builds the full set on 3 or 4 threads at idle priority and hands back the finished one when the game asks for an identical pipeline. The gain is up to the whole 15 to 30 s wait. Epic builds on a pool of 75 percent of the hardware threads and keeps pipelines in memory to skip slow NVIDIA cache hits, and NVIDIA advises creating them early, asynchronously and at idle priority. NVIDIA drivers 577 to 581 serialized pipeline creation on a heap lock, and 4 threads stopped the blocking. An async `d3d12.dll` proxy already builds pipelines in the background for Final Fantasy VII. Each match must be byte identical, with the root signature checked.
2. **Run the texture streamer more often and let it start more loads.** On 0.9.1 it ran about once a second, started at most 128 loads a pass and skipped a pass while the resource manager was busy, as `docs/systems/texture-streamer.md` says. At 200 km/h the car covers 55 m between passes. Unreal spreads a full streaming update over about 5 frames. The gain is unmeasured, it needs the constants found again on 0.10.1, and it costs more CPU and more churn. `docs/research/streaming-ahead-of-the-car.md` covers what to stream.
3. **Stay inside the video memory budget.** Microsoft says a process over budget will be frozen at intervals, and Nixxes aims at 80 to 90 percent of a rolling minimum budget. The cheap steps are a video memory reservation, residency priorities on the tile pool and mesh heaps, and the game's own pool sizing run again once the budget recovers. It guards against the 8.5 ms a frame measured over budget.
4. **A faster DirectStorage lane for the player's car**, only if its queues turn out backed up. Requests may complete in any order and a signal fires once everything before it is done, so the proxy can send the car's requests to a high priority twin queue as long as it holds the game's fence until both queues signal. Priority weighting is documented only for Xbox, and the C++ mod found the drive was about 1 s of a 13 s load. The gain is up to the 1 to 9 s car upload at the end of a free roam load.

## Hitches during play, ranked

1. **Pipelines first built during play.** Each costs roughly 50 ms going by the preload's rate, and Epic puts one made on demand at 100 ms or more. Key lists gathered across cars, tracks and weather on one build can be merged and preloaded, much as Microsoft's state object databases ship ahead of time. It removes the hitches on new content, multiplayer cars among them, and does nothing for the band of slow frames. Keys are tied to the build and maybe to settings, and 0.9.1 drew wrong materials with the cache on.
2. **Input polling and device scans, the sim racing case.** Microsoft says not to poll empty XInput slots every frame, one developer measured each such call at several ms, DirectInput enumeration stalled 5 to 10 s behind one bad USB driver, and Elden Ring's best known stutter fix targets how its engine handles device changes. A wheel, pedals, a shifter and button boxes are the worst case. Hooks on the input imports would time each call by thread, check empty slots every 2 s and move rescans off the game thread, as long as plugging a device in mid session still works.
3. **Give the GPU the power the CPU wastes.** NVIDIA's Dynamic Boost moved a laptop GPU from 80 to 95 W while the CPU went from 45 to 20 W, and laptop GPUs gain 0.16 to 0.76 percent of frame rate per watt between 80 and 100 W. Spinning worker threads raise heat and cause downclocking. The levers are smaller pools through the game's own `simulatedcores` flag and EcoQoS on the loading workers while driving. That gives about 1.5 to 11 percent, only where the GPU sits on its power cap, and fewer workers can lengthen CPU frames in multiplayer. Nobody has published the net effect.
4. **Resource creation on the critical thread.** A Nixxes engineer has seen these calls take milliseconds, and Unreal froze for seconds creating memory pools. An outside DLL can set the heap flag that skips zeroing memory the process freed itself, or recycle objects the game keeps recreating, as vkd3d-proton's Elden Ring workaround did, by a secondhand account. Counting the calls comes first, and memory read before it is written shows garbage.
5. **Where the game pins its threads.** A game thread on CPU 0 shares the core that takes most driver interrupts, an iRacing community claim whose data mixes several changes. Two busy threads on one physical core run at about 65 percent each, and a game thread on an Intel efficiency core cost Atlas Fallen up to 50 percent. A hook logs every mask the game sets and moves the critical threads where needed.

## The rest, briefly

- Keep DirectStorage's GPU decompression off. It keeps two extra staging buffers in video memory, which matches the 260 MB it freed, and without it staging uses system memory, so shrinking the 128 MB buffer saves no video memory.
- Heaps created not resident and made resident asynchronously, only if heap creation shows in frame spikes, since making memory resident at creation blocks the calling thread.
- A sampler mip bias is a trap, since the feedback shaders measure against the loaded level, so it probably blurs without cutting what gets requested. Sampler feedback streaming needs the engine's own shaders.
- A frame limiter repeats the game's own cap and Reflex, and external limiters add about a frame of lag. The exe already calls `timeBeginPeriod`. EcoQoS opt out, MMCSS, process priority and SMT off showed no measured gain.
- Physics, AI and netcode leave nothing safe from outside beyond pool sizes and the traffic cap, which trades content.
- Steam and network calls are worth timing on the game thread, since Elden Ring froze on achievements while Steam was offline.
- After a driver update, NVIDIA's Auto Shader Compilation, driver 595.97 or newer and off by default, rebuilds DX12 caches while the PC is idle, which makes it advice for players. Advanced Shader Delivery came to RTX cards with driver 621.01, and publishers submit through Microsoft, so it is Kunos' call. NVIDIA's cache defaults to 16 GB, so it is unlikely to push this game's pipelines out.

## Measuring

1. Time every pipeline and root signature creation by thread during the preload and a free roam load, with a CPU sample of the preload to see waits on the driver's heap lock.
2. Tag each slow frame with PresentMon 2's GPU busy against CPU busy, and check whether slow frames recur every Nth frame.
3. A spike recorder in the mod, with CPU time per thread each frame through `QueryThreadCycleTime`, the duration and thread of every hooked call, and the last 120 frames written out after any frame over twice the median. It needs no admin rights.
4. NVML's clock event reasons say whether the GPU sits on its power cap in free roam, and Windows reports how much video memory it demoted to system memory.
5. Each streamer pass at speed, its timing, loads started and refused and passes skipped, with the budget and usage 10 times a second and DirectStorage's queue depth during the car's upload.
6. A and B runs, `simulatedcores` at 16, 12 and 8, the traffic cap at 80, 40 and 0, a wheel and extra USB devices plugged in or not, mains against battery. `SetBackgroundProcessingMode` stops the driver recompiling shaders mid test, as PIX does. PIX timing captures started from inside the game need elevation.

## Sources

- Epic on pipeline precaching, dev.epicgames.com/documentation/en-us/unreal-engine/pso-precaching-for-unreal-engine, and on runtime compiles, dev.epicgames.com/documentation/unreal-engine/avoiding-runtime-shader-compilation-in-unreal-engine
- NVIDIA on pipeline objects, developer.nvidia.com/blog/advanced-api-performance-pipeline-state-objects
- The NVIDIA driver heap lock, forums.unrealengine.com/t/pso-precaching-serialized-due-to-nv-driver-lock/2682256
- The Final Fantasy VII pipeline proxy, overclock3d.net/news/software/modder-fixes-final-fantasy-7-remake-rebirth-shader-stutters-on-pc/
- Unreal streaming configuration, dev.epicgames.com/documentation/en-us/unreal-engine/texture-streaming-configuration-in-unreal-engine
- Residency and reservation, learn.microsoft.com/en-us/windows/win32/direct3d12/residency and learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/nf-dxgi1_4-idxgiadapter3-setvideomemoryreservation
- Nixxes on budgets and creation costs, hvonck.com/blog/series/from-committed-to-demoted/fctd-12-advanced-budgets-and-demotion/ and hvonck.com/blog/series/from-committed-to-demoted/fctd-09-common-beginner-mistakes/
- DirectStorage guidance, github.com/microsoft/DirectStorage/blob/main/Docs/DeveloperGuidance.md, and Xbox priorities, learn.microsoft.com/en-in/gaming/gdk/docs/reference/system/dstorage/enums/dstorage_priority
- Microsoft's state object databases, developer.microsoft.com/en-us/games/articles/2026/03/gdc-2026-advanced-shader-delivery-on-windows/, and Advanced Shader Delivery, devblogs.microsoft.com/directx/advanced-shader-delivery-whats-new-at-gdc-2026/
- XInput polling, learn.microsoft.com/en-us/windows/win32/xinput/getting-started-with-xinput, hero.handmade.network/forums/code-discussion/t/847/p/4815 and stackoverflow.com/a/40449680
- The Elden Ring stutter fix, nexusmods.com/eldenring/mods/4664/
- Dynamic Boost, pcworld.com/article/393737/up-close-with-nvidias-dynamic-boost-feature-for-gaming-laptops.html, and laptop GPU power, notebookcheck.net/Nvidia-s-TDP-values-for-the-RTX-4050-4060-and-4070-Laptop-do-not-matter-for-gaming.698161.0.html
- Spinning workers, unity.com/blog/engine-platform/improving-job-system-performance-2022-2-part-2, and EcoQoS, learn.microsoft.com/en-us/windows/win32/procthread/quality-of-service
- Heap creation flags, devblogs.microsoft.com/directx/coming-to-directx-12-more-control-over-memory-allocation/, and vkd3d-proton 2.6, github.com/HansKristian-Work/vkd3d-proton/releases/tag/v2.6
- Thread placement, rcsracing93.github.io/iracing-stutter-fix/guide.html, threadreaderapp.com/thread/1842486240697786795 and intel.com/content/www/us/en/developer/articles/technical/optimizing-threading-for-gaming-performance.html
- NVIDIA Auto Shader Compilation, techpowerup.com/347912/nvidia-launches-auto-shader-compilation-for-faster-game-loading-and-less-stuttering, and its cache size, nvidia.custhelp.com/app/answers/detail/a_id/5735/~/deleting-nvidia-shader-cache-files
- NVML clock reasons, docs.nvidia.com/deploy/nvml-api/api/group__nvmlClocksEventReasons.html, thread cycle time, learn.microsoft.com/en-us/windows/win32/api/realtimeapiset/nf-realtimeapiset-querythreadcycletime, and background processing mode, learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device6-setbackgroundprocessingmode
