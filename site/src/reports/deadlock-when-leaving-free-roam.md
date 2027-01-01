---
title: Deadlock when leaving free roam
summary: The main thread and a terrain loading job can wait for each other if free roam is unloaded while the texture pool is full.
found: '2026-12-13'
version: 0.10.1 and 0.10.2
fixes: [exit-freeze-fix]
code:
  - ['0x1EA0410', 'Tile allocation loop, cancel flag check']
  - ['0x1EA0426', 'Tile allocation loop, attempt to take a tile from the pool']
references:
  - ['Fence-Based Resource Management, Microsoft', 'https://learn.microsoft.com/en-us/windows/win32/direct3d12/fence-based-resource-management', 'Shows how memory is reused once a fence confirms that the GPU has finished the frame that used it.']
---

## Symptoms

When the player leaves free roam, the game can stop responding and then has to be closed in Task Manager. This happened in three of six visits to free roam in one day on a laptop with an RTX 3060 and 6 GB of VRAM. CPU usage stays high during the hang because the loading threads keep retrying.

## Root cause

Streamed texture detail is stored in a pool whose size depends on the available VRAM. In these sessions it was 1 GB, divided into 16,384 tiles of 64 KB. The tiles of a released texture are added to a list for the current frame and return to the pool a few frames later, when the GPU can no longer be using them.

While free roam is being unloaded, the destructor of the terrain renderer runs on the main thread and waits for a terrain job. If that job is loading a texture and the pool is full, it waits in a loop for a free tile. The tiles of released textures return to the pool only when a new frame starts, and frames are started by the main thread, which is still waiting for the job.

The stacks of one hung process show the main thread in the destructor and two of the three loading threads in the allocation loop. In two other hangs, the main thread was waiting for a job counter in its main loop. In one of these, all 16,384 tiles were in use. This number probably includes released tiles that had not yet returned to the pool.

## Fix in ACEvoPerf

The allocation loop checks a cancel flag, but the game does not set it when free roam is unloaded. ACEvoPerf sets the flag if no frame has been rendered for 10 seconds and Windows reports the window as not responding. The game then cancels the load through its own code path. In one recorded case, unloading finished two seconds later.

Independently of this, ACEvoPerf cancels individual loads if the pool stays full for 5 seconds, or for 20 seconds if no part of the texture has been loaded yet. Depending on the blocked load, the game can still hang for 5 to 10 seconds or slightly longer.

## Suggested fix

Cancel pending texture loads before the terrain renderer is destroyed. In addition, released tiles could return to the pool once a GPU fence has been signalled [\[1\]](#reference-1), so that their return no longer depends on the main thread.
