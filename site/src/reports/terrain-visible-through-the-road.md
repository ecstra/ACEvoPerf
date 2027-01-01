---
title: Terrain visible through the road
summary: Small mesh buffers occupy far more VRAM than their data requires. Once the mesh budget is nearly used up, nearby roads can remain at their lowest level of detail, which lies partly below the terrain.
found: '2026-12-24'
version: 0.10.2
fixes: [mesh-packing]
code:
  - ['0x1E946B3', 'Creation of the vertex buffer of a mesh']
  - ['0x1E92348', 'Creation of the index buffer of a mesh']
  - ['0x1FFFA38', 'Distance calculation using the untransformed bounding box']
references:
  - ['Direct3D 12 Tight Placed Resource Alignment, Microsoft', 'https://microsoft.github.io/DirectX-Specs/d3d/D3D12TightPlacedResourceAlignment.html', 'Placed buffers are aligned to 64 KB by default.']
  - ['Uploading Different Types of Resources, Microsoft', 'https://learn.microsoft.com/en-us/windows/win32/direct3d12/uploading-resources', 'Shows how vertex data and other data are suballocated from a single buffer.']
---

## Symptoms

After some time in free roam, the terrain becomes visible through the road close to the car.

## Root cause

Each vertex and index buffer is a separate placed resource in one of the game's heaps. Direct3D 12 aligns placed buffers to 64 KB by default [\[1\]](#reference-1), so small buffers leave most of their memory unused. In a captured frame, 6,014 static buffers contained 435 MB of data but occupied 714 MB.

The game counts the occupied size against its mesh budget. Above 90% of the budget, it does not load any higher level of detail, even for models close to the camera. At the lowest level, many road pieces are partly below the terrain. Of 161 road pieces around one village, 56 intersect the terrain at the lowest level and none at the highest.

A second bug affects the loading priority of individually placed models. The game measures the distance to the centre of the bounding box stored in the model file, without applying the world transform. A road 20 m from the camera was treated as if it were more than 5 km away. In the captured frame, correcting the distance alone would not have helped, because more than 90% of the budget was in use.

These findings are based on the game's code and files, a captured frame and recordings. Roads at their lowest level of detail were recorded while driving, but not together with visible terrain. Houses that go missing in free roam may have the same cause, which has not been confirmed.

## Fix in ACEvoPerf

Most vertex and index buffers of up to 256 KB, and the bone buffers of animated models, are placed in shared blocks of 4 MB. In a five-minute replay, this reduced the average VRAM usage from 4,252 to 4,036 MB, and the budget no longer delayed any loads. On full servers, it can still run out for a few seconds. ACEvoPerf does not correct the distance calculation.

## Suggested fix

Suballocate small vertex and index buffers from larger buffers [\[2\]](#reference-2), and calculate the distance using the transformed bounding box.
