---
title: GPU crash caused by deleted textures
summary: The descriptor of a deleted texture remains in the descriptor heap. A shader that accesses it can read freed memory, which crashes the GPU.
found: '2026-12-23'
version: 0.10.2
fixes: [gpu-crash-fix]
code:
  - ['0x1EA3C90', 'Descriptor index release']
  - ['0x1E90A90', 'Null descriptors written at startup']
  - ['0x3B24F90', 'Terrain pixel shader']
references:
  - ['D3D12 Resource Binding Functional Spec, Object Lifetime Management, Microsoft', 'https://microsoft.github.io/DirectX-Specs/d3d/ResourceBinding.html', 'The application has to make sure that the GPU has completed all references to a resource before the resource is freed.']
  - ['D3D12 Resource Binding Functional Spec, NULL Descriptors, Microsoft', 'https://microsoft.github.io/DirectX-Specs/d3d/ResourceBinding.html#null-descriptors', 'Null descriptors represent an unbound resource. Accesses through a null SRV of a compatible type return default values.']
---

## Symptoms

The game freezes for several seconds and closes with a graphics device error. It occurred once during normal driving in free roam. It can be triggered by jumping between positions in a free roam replay. Such replays were recorded with a test build of ACEvoPerf.

## Root cause

Shaders access textures through an index into a descriptor heap. When the game deletes a texture, it marks the index as free but does not overwrite the descriptor. Until the index is reused, a shader that accesses it can read freed memory, and the GPU then reports a page fault. Direct3D 12 leaves it to the application to prevent this [\[1\]](#reference-1).

A GPU crash dump shows the fault in the terrain pixel shader, while it was reading a roughness texture. The memory at that address had last belonged to a texture that had been deleted 1.2 seconds earlier.

The deleted texture was at most 256 pixels wide, while the roughness textures of the terrain in free roam are at least 512 pixels wide. The terrain was therefore using an incorrect index, and the source of that index is still unknown. Only one crash dump is available, so a different cause cannot be ruled out for other GPU crashes.

## Fix in ACEvoPerf

ACEvoPerf writes a null texture descriptor before the index is released, so texture reads return zero until the index is reused. At this point, the GPU has already completed the frames that used the texture. The fix was tested by jumping between positions in a free roam replay.

| | Jumps | Crashes |
|---|---|---|
| Without the fix | 170 | 3 |
| With the fix | 561 | 0 |

## Suggested fix

Write a null descriptor [\[2\]](#reference-2) whenever an index is released, as the game already does for all texture and buffer entries at startup. The incorrect index in the terrain is a separate bug. With a null descriptor, it may appear as a black or incorrectly shaded patch.
