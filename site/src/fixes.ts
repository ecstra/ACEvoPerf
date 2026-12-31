// Every fix of the mod as a player meets it, in the order of the settings file. `key` is the name it has there and
// `line` its comment, without the part in brackets. `measured` is what a test of that fix gave on the test laptop, and
// is left out where there was none

export const effects = {
  fps: 'More FPS',
  stutter: 'Fewer stutters',
  sharp: 'Sharper picture',
  memory: 'More free VRAM',
  loading: 'Faster loading',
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
  note?: string;
}

export interface Group {
  id: string;
  name: string;
  about: string;
  fixes: Fix[];
}

export const groups: Group[] = [
  {
    id: 'loading',
    name: 'Loading',
    about: 'The time until you can drive.',
    fixes: [
      { key: 'faster-allocator', name: 'Tracks load faster', text: 'While a track loads, the game’s threads keep waiting for each other to get memory. The mod hands out memory without that queue.', effects: ['loading'], line: 'Faster memory allocator', measured: 'Free roam loaded about 6 seconds faster.' },
      { key: 'multithreading', name: 'The car loads with all threads', text: 'The track was ready, but the loading screen stayed because the car was still loading. The extra loading threads now stay on until the car is done too.', effects: ['loading'], line: 'Uses more CPU threads for loading' },
      { key: 'async-car-unload', name: 'Players leave without a hitch', text: 'When a player left the server, the game took their car apart all at once and you felt a short stutter. That now happens in the background.', effects: ['stutter'], line: 'Removes other players’ cars in the background' },
    ],
  },
  {
    id: 'terrain',
    name: 'Terrain',
    about: 'The open ground of free roam.',
    fixes: [
      { key: 'culling', name: 'Ground you can’t see is skipped', text: 'The game draws ground that lies behind a hill or behind you. The mod leaves it out.', effects: ['fps'], line: 'Skips terrain hidden behind hills' },
      { key: 'streaming', name: 'Fine ground only around you', text: 'The finest ground used to fill the memory for textures, and everything else got blurry. It’s now loaded only near your car.', effects: ['sharp', 'memory'], line: 'Loads full detail only around the car' },
      { key: 'vram-guard', name: 'New ground waits for room', text: 'When the texture memory was full, a new piece of ground made everything blurry at once. The mod waits until there’s room.', effects: ['sharp'], line: 'Waits for free VRAM before loading more' },
      { key: 'preload', name: 'The ground is ready at the start', text: 'Ground and plants still popped up after you had started driving. They’re now finished before the drive begins.', effects: ['loading'], line: 'Loads everything before the drive starts', measured: 'Ready 1 second before the start. It was 4 seconds after it.' },
      { key: 'async-unload', name: 'Old ground goes quietly', text: 'About twice a minute the game threw away ground you had left behind, and stood still for a moment. That now happens in the background.', effects: ['stutter'], line: 'Unloads old terrain in the background', measured: 'From 7 to 24 ms each time to under 1 ms.' },
      { key: 'road-cache', name: 'The road is there when you walk back', text: 'If you got out and walked around, the road could be missing when you came back to your car. Roads nearby now stay loaded.', effects: ['bug'], line: 'Keeps nearby roads loaded', note: 'Works up to about 1 km from the car.' },
    ],
  },
  {
    id: 'textures',
    name: 'Textures',
    about: 'What decides if a sign is sharp or mush.',
    fixes: [
      { key: 'visible-first', name: 'What you look at comes first', text: 'Texture memory went to things you weren’t even looking at, while the road in front of you stayed blurry. What’s on the screen now comes first.', effects: ['sharp'], line: 'Loads what you are looking at first' },
      { key: 'faster-streaming', name: 'Signs get sharp in time', text: 'Signs and roads often turned sharp only as you passed them. The mod looks for blurry textures four times a second. The game does it once.', effects: ['sharp'], line: 'Checks for blurry textures 4x as often' },
      { key: 'thumbnail-cleanup', name: 'Car pictures leave the memory', text: 'After you opened the car list or the map, the pictures of all cars stayed in memory, and the world got blurrier until you quit. They’re now unloaded.', effects: ['sharp', 'memory'], line: 'Unloads car thumbnails after use', measured: '283 MB of VRAM back.' },
      { key: 'smaller-logos', name: 'Brand logos show up at once', text: 'In free roam, the brand logos in the car list took seconds to appear. The mod loads them at the size you see them.', effects: ['loading'], line: 'Loads car brand logos at the size you see', measured: 'From about 5 seconds to under 1.' },
    ],
  },
  {
    id: 'vram',
    name: 'Video memory',
    about: 'Matters most on cards with 6 or 8 GB.',
    fixes: [
      { key: 'settings-change-fix', name: 'Still sharp after changing the graphics', text: 'Changing any graphics setting cut the texture memory in half until you restarted the game, and everything turned to mush. It now keeps its size.', effects: ['sharp', 'bug'], line: 'Textures stay sharp after changing graphics settings' },
      { key: 'free-unused-buffers', name: 'Unused memory is freed', text: 'The game sets memory aside for a feature it never uses. The mod gives it to textures and models.', effects: ['memory'], line: 'Clears buffers DirectStorage never uses' },
      { key: 'mesh-packing', name: 'Small models share their space', text: 'Small models took far more memory than they need. Packed together, more of them fit, and the scenery keeps its detail.', effects: ['memory'], line: 'Packs small meshes together', measured: 'About 200 MB less VRAM.' },
      { key: 'gradual-cleanup', name: 'Old textures go bit by bit', text: 'The game threw out everything it no longer needed in a single frame, and you felt it. Now it goes a little at a time.', effects: ['stutter'], line: 'Frees old VRAM bit by bit', measured: 'From up to 46 ms in one frame to 2 ms at most.' },
      { key: 'gpu-crash-fix', name: 'A graphics card crash is gone', text: 'The game sometimes used a texture it had already deleted, and that crashed the game. Such a texture is now drawn black.', effects: ['bug'], line: 'Fixes a GPU crash of the game', measured: 'It crashed about once in 57 jumps through a replay. With the fix, not once in 561.', note: 'Keep this one on.' },
      { key: 'batched-uploads', name: 'Big textures come in small parts', text: 'Placing one large ground texture could hold up the game. It’s now done in small parts.', effects: ['stutter'], line: 'Uploads textures in small batches', measured: 'From 89 ms to under 1 ms.', note: 'The full gain needs an NVIDIA card and Windows 11 22H2 or newer.' },
      { key: 'exit-freeze-fix', name: 'You can leave free roam', text: 'The game could freeze for good on the way back to the menu. The mod notices that it’s stuck and lets it go on.', effects: ['bug'], line: 'Fixes a freeze of the game when leaving free roam', note: 'It can take ten seconds until the mod steps in. Keep this one on.' },
    ],
  },
  {
    id: 'rendering',
    name: 'Rendering',
    about: 'Where most of the extra FPS come from.',
    fixes: [
      { key: 'occlusion-culling', name: 'Hidden objects are skipped', text: 'Houses, cars and trees that stand behind something else were still drawn in full. The mod skips them.', effects: ['fps'], line: 'Skips objects hidden behind others', note: 'Not yet in VR or on three screens.' },
      { key: 'triangle-culling', name: 'Hidden triangles are skipped', text: 'Even on a tree or a house in full view, most of the triangles face away from you or are too small to see. The mod sorts them out before they cost time.', effects: ['fps'], line: 'Skips triangles you can’t see', measured: 'From 68 to 75 FPS in a replay of one drive.' },
      { key: 'vertex-reuse', name: 'Plants are worked out once', text: 'For grass, fields and bushes the game did the same work for the same point several times. Now it does it once.', effects: ['fps'], line: 'Handles identical vertices only once', measured: 'About 1 to 2 FPS more.' },
      { key: 'cheaper-mirrors', name: 'Mirrors cost less in chase cam', text: 'From behind the car you barely see its mirrors, but they were drawn anew all the time. There they’re now updated less often. From the driver’s seat nothing changes.', effects: ['fps'], line: 'Updates mirrors less often in chase cam', measured: 'About 1 FPS more.' },
      { key: 'cloud-reuse', name: 'Changing the camera costs no FPS', text: 'Each time you changed the camera, the game drew all clouds from scratch, and the FPS dropped for about a second. The mod keeps the clouds.', effects: ['fps', 'stutter'], line: 'Keeps the clouds when the camera changes', measured: 'From 45 to 84 FPS in that second, with clouds on Ultra.' },
      { key: 'multithreading', name: 'Drawing uses more of the CPU', text: 'The work of preparing a frame was left to few threads. The mod spreads it over more of them.', effects: ['fps'], line: 'Uses more CPU threads', note: 'Helps when your CPU is the limit.' },
      { key: 'better-ao', name: 'No dark veil around moving things', text: 'Poles, trees and cars had a dark smudge around them while you were driving. The mod draws these shadows more cleanly.', effects: ['sharp'], line: 'Better ambient occlusion' },
      { key: 'faster-ui', name: 'The map and menus run faster', text: 'The map, the HUD and the menus did a lot of work for things that hadn’t changed. The mod leaves that out.', effects: ['fps', 'stutter'], line: 'Faster HUD, map and menus', measured: 'The map of a full server went from 42 to 65 FPS.' },
      { key: 'fast-math', name: 'Faster math for moving things', text: 'In every frame the game works out where everything that moves is. The mod does the same sums faster.', effects: ['fps'], line: 'Faster math for everything that moves', note: 'It made no difference on the test laptop. It can only help when your CPU is the limit.' },
      { key: 'async-submit', name: 'Frames go out on their own thread', text: 'Handing a finished frame to the graphics card held up the main thread of the game. Another thread does it now.', effects: ['fps'], line: 'Sends frames to the GPU on an extra thread', measured: 'The main thread has 1.7 ms less to do in each frame.', note: 'Helps when your CPU is the limit.' },
    ],
  },
  {
    id: 'physics',
    name: 'Physics and traffic',
    about: 'How things move, yours and everyone else’s.',
    fixes: [
      { key: 'interpolation', name: 'Everything moves smoothly', text: 'The physics runs at its own pace, so the road and the cars around you shook a little from frame to frame. Everything is now shown where it is at that very moment.', effects: ['stutter'], line: 'Smooth motion between physics steps' },
      { key: 'traffic-jump-fix', name: 'Traffic stays on the road', text: 'A car ahead of you could jump up or down for a moment when you got close to it. It now stays on the ground.', effects: ['bug'], line: 'Traffic no longer jumps when it gets close', note: 'A car you touch can still jump.' },
      { key: 'traffic-smoothing', name: 'Smooth traffic online', text: 'On servers the traffic crawled and lurched. Each car now moves at its real speed between two updates from the server.', effects: ['stutter'], line: 'Smooth traffic on online servers' },
      { key: 'grass-jump-fix', name: 'Grass no longer throws you into the air', text: 'On grass the tyres sometimes got the height of the ground under another car. Yours was thrown up or sank in. Now they only get their own.', effects: ['bug'], line: 'Cars no longer get thrown into the air on grass' },
      { key: 'path-cache', name: 'People remember their way', text: 'The game kept searching for the paths that people walk on. The mod remembers them.', effects: ['fps'], line: 'Remembers the paths people walk on', note: 'It made no difference on the test laptop. It can only help when your CPU is the limit.' },
      { key: 'idle-sleep', name: 'The physics takes breaks', text: 'The physics kept a CPU core busy all the time, even with nothing to do. It now rests between two steps.', effects: [], line: 'Lets the CPU rest between physics steps', measured: 'From 99 to 32 percent of one core.' },
      { key: 'async-cleanup', name: 'Old shapes go quietly', text: 'Once or twice a minute the world stood still for a moment while the game cleared away old collision shapes. That now happens in the background.', effects: ['stutter'], line: 'Cleans up old collision shapes in the background', measured: 'It stood still for 14 to 22 ms each time. Now it doesn’t.' },
      { key: 'smooth-resume', name: 'No jump after a pause', text: 'When you came back from a pause, the car jumped, and online the picture froze. The mod waits until the HUD is ready.', effects: ['stutter', 'bug'], line: 'Loads the HUD smoothly after a pause', measured: 'The longest frame went from 160 to 20 ms.' },
    ],
  },
];

export const count = groups.reduce((sum, group) => sum + group.fixes.length, 0);
