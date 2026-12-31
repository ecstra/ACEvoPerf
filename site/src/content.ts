// What the home page says, in one place. The fixes have a file of their own

const repo = 'https://github.com/ecstra/ACEvoPerf';

export const links = {
  repo,
  download: `${repo}/releases/latest`,
  releases: `${repo}/releases`,
  issues: `${repo}/issues`,
  docs: `${repo}/blob/main/docs/README.md`,
  licence: `${repo}/blob/main/LICENSE`,
  overtake: 'https://www.overtake.gg/downloads/acevoperf.86467/',
};

export const version = '0.10.2';
export const tagline = ['A performance mod', 'for Assetto Corsa EVO'] as const;
export const lede = 'More FPS and less stutter, and the missing roads and buildings are back.';

/** An address on this site, wherever it is served from. */
export const page = (path: string) => `${import.meta.env.BASE_URL.replace(/\/$/, '')}/${path}`;

/**
 * Five places of one drive at the highest settings, in the order one passes them. The FPS are those of the two seconds
 * around each picture, and `rest` is where the cut comes to stand, in percent from the left.
 */
export const places = [
  { id: 'houses', name: 'The first houses', what: 'You drive into Nürburg, and the houses on both sides of the road are missing.', normal: 42, mod: 58, rest: 50 },
  { id: 'hotel', name: 'A whole street', what: 'A little further, the buildings are gone. A few stones of their walls hang in the air.', normal: 52, mod: 65, rest: 50 },
  { id: 'bridge', name: 'The bridge', what: 'The walls under the bridge are missing, and you see water where they should be.', normal: 50, mod: 70, rest: 50 },
  { id: 'pavement', name: 'The pavement', what: 'At the race track there is no pavement, no railing and no street lamp.', normal: 51, mod: 67, rest: 54 },
  { id: 'lane', name: 'The road itself', what: 'And here the ground covers the road you are driving on.', normal: 41, mod: 58, rest: 50 },
] as const;

/** Four drives, each number as [normal, with the mod]. */
export const drives = [
  { name: 'By day', where: 'Free roam, dry', fps: [60, 80], low: [37, 59] },
  { name: 'Rain at night', where: 'Free roam, heavy rain', fps: [50, 61], low: [31, 47] },
  { name: 'Highest settings', where: 'Free roam by day', fps: [38, 49], low: [17, 37] },
  { name: 'In a race', where: '28 cars by day', fps: [75, 87], low: [57, 63] },
] as const;
