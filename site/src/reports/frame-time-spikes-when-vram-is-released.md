---
title: Frame time spikes when VRAM is released
summary: The main thread releases all unused textures and buffers in a single frame, which contributes to long frames while driving.
found: '2026-12-25'
version: 0.10.2
fixes: [gradual-cleanup]
code:
  - ['0x1EA3B90', 'Release list processing']
  - ['0x206D000', 'Release of one texture or buffer']
references:
  - ['Incremental Garbage Collection, Unreal Engine', 'https://dev.epicgames.com/documentation/en-us/unreal-engine/incremental-garbage-collection-in-unreal-engine', 'Splits the reachability analysis of the garbage collector across several frames with a time limit per frame.']
---

## Symptoms

While driving in free roam, individual frames take much longer than the others, sometimes at intervals of about one second.

## Root cause

Textures and buffers that are no longer needed are added to a list. A few frames later, the main thread releases the entire list at the start of a frame. Each release requires a call to the graphics driver, so the duration depends on the number of objects in the list. Most of them are probably textures discarded by the texture streamer, which also runs about once per second.

In a five-minute drive, 97 frames took at least 8 ms longer than usual. In 21 of these, releasing memory took at least 4 ms. In two frames of 40 and 46 ms, it took at least 14 ms. The median frame time was 15 ms.

## Fix in ACEvoPerf

The objects are placed in a queue. ACEvoPerf spends about 1 ms per frame on releasing them, but always releases at least one thirtieth of the queue. If more than 128 MB is waiting, the oldest objects are released immediately until 128 MB is left. In a later session, 50,922 objects were released over 6,358 frames. While driving, the release took no more than 2 ms in any frame. This does not include the time spent waiting for a lock in the driver, which exceeded 4 ms in three frames.

## Suggested fix

Limit the time spent per frame on releasing memory, and continue with the remaining objects in the next frame. Unreal Engine can apply the same principle to a part of its garbage collection [\[1\]](#reference-1).
