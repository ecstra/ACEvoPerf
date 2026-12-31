// Every fix of the mod as a player meets it, in the order of the settings file. `key` is the name it has there and
// `line` its comment, without the part in brackets. `measured` is what a test of that fix gave on the test laptop, and
// is left out where there was none

export const effects = {
  fps: 'FPS',
  stutter: 'Stutter',
  sharp: 'Image quality',
  memory: 'VRAM',
  loading: 'Loading',
  bug: 'Bugs',
} as const;

export type Effect = keyof typeof effects;

export interface Fix {
  key: string;
  name: string;
  text: string;
  effects: Effect[];
  line: string;
  measured?: string;
}

export interface Group {
  id: string;
  name: string;
  fixes: Fix[];
}

export const groups: Group[] = [
  {
    id: 'loading',
    name: 'Loading',
    fixes: [
      { key: 'faster-allocator', name: 'Faster track loading', text: 'Replaces the game’s memory allocator, which made loading threads wait for each other.', effects: ['loading'], line: 'Faster memory allocator', measured: 'Free roam load time 24 → 18 s' },
      { key: 'multithreading', name: 'More threads for car loading', text: 'Keeps the extra loading threads until the car is loaded too. The game drops them as soon as the track is done.', effects: ['loading'], line: 'Uses more CPU threads for loading' },
      { key: 'async-car-unload', name: 'Stutter when a player leaves', text: 'Removes the car on a background thread instead of in a single frame.', effects: ['stutter'], line: 'Removes other players’ cars in the background' },
    ],
  },
  {
    id: 'terrain',
    name: 'Terrain',
    fixes: [
      { key: 'culling', name: 'Terrain culling', text: 'Skips terrain behind hills or outside the view.', effects: ['fps'], line: 'Skips terrain hidden behind hills' },
      { key: 'streaming', name: 'Terrain detail around the car', text: 'Only loads the highest terrain detail around the car. Loading it everywhere filled the texture memory and made everything else blurry.', effects: ['sharp', 'memory'], line: 'Loads full detail only around the car' },
      { key: 'vram-guard', name: 'Textures turning blurry as terrain loads', text: 'New terrain waits while the texture memory is full, so it can’t push other textures out.', effects: ['sharp'], line: 'Waits for free VRAM before loading more' },
      { key: 'preload', name: 'Pop-in at the start', text: 'Terrain and plants finish loading before the drive starts.', effects: ['loading'], line: 'Loads everything before the drive starts', measured: 'Finished 1 s before the start instead of 4 s after it' },
      { key: 'async-unload', name: 'Stutter from unloading terrain', text: 'Unloads old terrain on a background thread. The game stalled for it about twice a minute.', effects: ['stutter'], line: 'Unloads old terrain in the background', measured: 'Stalls of 7 to 24 ms → under 1 ms' },
      { key: 'road-cache', name: 'Missing road after leaving the car', text: 'If you got out and walked around, the road could be missing when you came back. The mod keeps roads within about 1 km loaded.', effects: ['bug'], line: 'Keeps nearby roads loaded' },
    ],
  },
  {
    id: 'textures',
    name: 'Textures',
    fixes: [
      { key: 'visible-first', name: 'Texture priority', text: 'Textures on screen are loaded before textures you can’t see.', effects: ['sharp'], line: 'Loads what you are looking at first' },
      { key: 'faster-streaming', name: 'Faster texture streaming', text: 'Checks for blurry textures four times a second instead of once, so signs and roads sharpen earlier.', effects: ['sharp'], line: 'Checks for blurry textures 4x as often' },
      { key: 'thumbnail-cleanup', name: 'Car thumbnails left in VRAM', text: 'Car thumbnails from the car list and the map stayed in VRAM until you quit the game.', effects: ['sharp', 'memory'], line: 'Unloads car thumbnails after use', measured: '283 MB of VRAM freed' },
      { key: 'smaller-logos', name: 'Brand logos slow to load', text: 'The brand logos in the free roam car list were loaded far larger than they are shown.', effects: ['loading'], line: 'Loads car brand logos at the size you see', measured: 'Load time 5 s → under 1 s' },
    ],
  },
  {
    id: 'vram',
    name: 'VRAM',
    fixes: [
      { key: 'settings-change-fix', name: 'Blurry textures after changing settings', text: 'Changing any graphics setting cut the texture memory in half until you restarted the game.', effects: ['sharp', 'bug'], line: 'Textures stay sharp after changing graphics settings' },
      { key: 'free-unused-buffers', name: 'Unused DirectStorage buffers', text: 'Frees VRAM that the game reserves for DirectStorage and never uses.', effects: ['memory'], line: 'Clears buffers DirectStorage never uses' },
      { key: 'mesh-packing', name: 'Mesh packing', text: 'Packs small meshes together, because each one took up much more VRAM than it needed.', effects: ['memory'], line: 'Packs small meshes together', measured: 'VRAM in a replay 4,252 → 4,036 MB' },
      { key: 'gradual-cleanup', name: 'Stutter from freeing VRAM', text: 'The game freed all of its unused VRAM in one frame. The mod spreads this over several frames.', effects: ['stutter'], line: 'Frees old VRAM bit by bit', measured: 'Up to 46 ms in one frame → 2 ms at most' },
      { key: 'gpu-crash-fix', name: 'GPU crash', text: 'The game could crash because it used a texture that had already been deleted. Leave this one on.', effects: ['bug'], line: 'Fixes a GPU crash of the game', measured: '1 crash in 57 replay skips → 0 in 561' },
      { key: 'batched-uploads', name: 'Stutter from texture uploads', text: 'Large terrain textures are uploaded in small parts. The full effect needs an NVIDIA card and Windows 11 22H2 or newer.', effects: ['stutter'], line: 'Uploads textures in small batches', measured: 'Upload time 89 ms → under 1 ms' },
      { key: 'exit-freeze-fix', name: 'Freeze when leaving free roam', text: 'The game could hang on the way back to the main menu. With the mod it recovers, though that can take 10 seconds or more. Leave this one on.', effects: ['bug'], line: 'Fixes a freeze of the game when leaving free roam' },
    ],
  },
  {
    id: 'rendering',
    name: 'Rendering',
    fixes: [
      { key: 'occlusion-culling', name: 'Occlusion culling', text: 'Skips objects hidden behind others. Not available in VR or on triple screens yet.', effects: ['fps'], line: 'Skips objects hidden behind others' },
      { key: 'triangle-culling', name: 'Triangle culling', text: 'Skips triangles that face away from the camera or are too small to see.', effects: ['fps'], line: 'Skips triangles you can’t see', measured: '68 → 75 FPS in a replay' },
      { key: 'vertex-reuse', name: 'Vertex reuse', text: 'Processes the vertices of grass, crops and bushes once instead of several times.', effects: ['fps'], line: 'Handles identical vertices only once', measured: '78 → 80 FPS in a replay' },
      { key: 'cheaper-mirrors', name: 'Mirrors in chase cam', text: 'Mirrors are updated less often in chase cam. Nothing changes in cockpit view.', effects: ['fps'], line: 'Updates mirrors less often in chase cam', measured: '71 → 72 FPS' },
      { key: 'cloud-reuse', name: 'FPS drop when changing the camera', text: 'Every camera change made the game render all clouds from scratch.', effects: ['fps', 'stutter'], line: 'Keeps the clouds when the camera changes', measured: '45 → 84 FPS during camera changes, with clouds on Ultra' },
      { key: 'multithreading', name: 'More threads for rendering', text: 'Spreads the CPU work for each frame over more threads. Helps if you’re CPU limited.', effects: ['fps'], line: 'Uses more CPU threads' },
      { key: 'better-ao', name: 'Dark ghosting around objects', text: 'Ambient occlusion left dark smudges around poles, trees and cars while driving.', effects: ['sharp'], line: 'Better ambient occlusion' },
      { key: 'faster-ui', name: 'Slow map, HUD and menus', text: 'The game kept updating parts of the UI that hadn’t changed.', effects: ['fps', 'stutter'], line: 'Faster HUD, map and menus', measured: '42 → 65 FPS on the map of a full server' },
      { key: 'fast-math', name: 'Faster math for moving objects', text: 'Faster position math for everything that moves. No gain on the test laptop, but it might help a slower CPU.', effects: ['fps'], line: 'Faster math for everything that moves' },
      { key: 'async-submit', name: 'Separate submit thread', text: 'Sends frames to the GPU from a separate thread, which takes load off the main thread.', effects: ['fps'], line: 'Sends frames to the GPU on an extra thread', measured: 'Main thread time per frame 14.9 → 13.1 ms' },
    ],
  },
  {
    id: 'physics',
    name: 'Physics and traffic',
    fixes: [
      { key: 'interpolation', name: 'Shaking road and cars', text: 'Interpolates the road and other cars, which shook slightly because physics and rendering run at different rates.', effects: ['stutter'], line: 'Smooth motion between physics steps' },
      { key: 'traffic-jump-fix', name: 'Jumping traffic', text: 'Traffic cars could jump for a moment as you got close. They can still jump a little when you touch them.', effects: ['bug'], line: 'Traffic no longer jumps when it gets close' },
      { key: 'traffic-smoothing', name: 'Jerky traffic online', text: 'Keeps traffic moving at its real speed between server updates. It used to slow to a crawl and then jerk forward.', effects: ['stutter'], line: 'Smooth traffic on online servers' },
      { key: 'grass-jump-fix', name: 'Cars launched by grass', text: 'On grass, a tyre could read the ground height under another car instead of its own. That threw your car into the air or sank it into the ground.', effects: ['bug'], line: 'Cars no longer get thrown into the air on grass' },
      { key: 'path-cache', name: 'Pedestrian paths', text: 'Caches the paths that pedestrians walk on. Made no difference in testing.', effects: ['fps'], line: 'Remembers the paths people walk on' },
      { key: 'idle-sleep', name: 'CPU load from physics', text: 'The physics thread kept a CPU core busy even when it had nothing to do.', effects: [], line: 'Lets the CPU rest between physics steps', measured: '99 → 32% of one core' },
      { key: 'async-cleanup', name: 'Stutter from physics cleanup', text: 'The game stalled once or twice a minute to remove old collision shapes. Moved to a background thread.', effects: ['stutter'], line: 'Cleans up old collision shapes in the background', measured: 'Stalls of 14 to 22 ms → none' },
      { key: 'smooth-resume', name: 'Stutter after a pause', text: 'The car jumped when you unpaused, and online the picture froze for a moment.', effects: ['stutter', 'bug'], line: 'Loads the HUD smoothly after a pause', measured: 'Longest frame 160 → 20 ms' },
    ],
  },
];

export const count = groups.reduce((sum, group) => sum + group.fixes.length, 0);
