---
title: Ineffective occlusion culling in free roam
summary: The depth tolerance of the occlusion test is so large that only objects close to the camera can hide a car or a house, and the terrain is excluded from the test.
found: '2026-12-22'
version: 0.10.2
fixes: [occlusion-culling, culling]
code:
  - ['0x2129EA2', 'Default depth tolerance of 0.06']
  - ['0xC7EE7E', 'Terrain tile height of 1,000 m']
  - ['0x212A9D0', 'Terrain exclusion from the occlusion test']
references:
  - ['Depth Precision Visualized, NVIDIA', 'https://developer.nvidia.com/content/depth-precision-visualized', 'The value in the depth buffer is proportional to the reciprocal of the distance, so a fixed difference in depth does not correspond to a fixed distance.']
  - ['Continuous Distance-Dependent Level of Detail for Rendering Heightmaps, F. Strugar', 'https://github.com/fstrugar/CDLOD/blob/master/cdlod_paper_latest.pdf', 'Each terrain node stores the minimum and maximum height of the area it covers.']
---

## Symptoms

The GPU renders many objects that are not visible, which reduces the frame rate in free roam. One captured frame, with the car parked and the camera inside a bush, contained 207 terrain tiles with 8,192 triangles each. Only 22 of these tiles were visible. In its main pass, parked cars accounted for 951,000 triangles and 48 visible pixels.

## Root cause

The game tests instanced objects, such as parked cars and repeated houses, against the depth buffer of the previous frame. An object is culled if the stored depth is closer to the camera than the object by more than a fixed tolerance. The default tolerance is 0.06, while trees, grass and small plants use 0.0005. The depth buffer stores approximately 0.1 divided by the distance in metres, so the difference between two depth values shrinks quickly with the distance [\[1\]](#reference-1). With a tolerance of 0.06, only an object within 1.67 m of the camera can occlude a car or a house.

The terrain is excluded from the test. The code that places the terrain tiles does not use their actual heights and gives each tile a bounding box with a height of at least 1,000 m. An occlusion test with these boxes would rarely cull a tile. The same boxes are used for frustum culling, so tiles far outside the view are drawn as well. The terrain is rendered again for shadows, mirrors and reflections.

## Fix in ACEvoPerf

ACEvoPerf compares distances in metres and culls an object if the occluder is closer by more than 3 m plus 1% of the occluder's distance. The test also accounts for the camera movement since the previous frame. It is not active in VR or on triple screens. For the terrain, ACEvoPerf determines the height range of each tile from the game's files and includes the tiles in the test.

When a captured frame with the car parked was replayed on a laptop with an RTX 3060, the new occlusion test reduced the GPU time from 16.5 to 13.3 ms. In a separate measurement, the correct terrain heights alone reduced it from 18.9 to 18.2 ms. Both were measured at a render resolution of 1443 x 812 and do not include DLSS.

## Suggested fix

Compare distances in metres, or scale the tolerance with the depth. Store the height range of each terrain tile, as in the CDLOD algorithm [\[2\]](#reference-2), and use it for the bounding box, so that the terrain can be included in the test.
