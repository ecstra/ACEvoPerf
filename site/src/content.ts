// What the home page says, in one place. The fixes have a file of their own

const repo = 'https://github.com/ecstra/ACEvoPerf';

export const links = {
  repo,
  download: `${repo}/releases/latest`,
  releases: `${repo}/releases`,
  issues: `${repo}/issues`,
  discussions: `${repo}/discussions`,
  docs: `${repo}/blob/main/docs/README.md`,
  reports: `${repo}/blob/main/docs/technical-reports-0.10.2.pdf`,
  licence: `${repo}/blob/main/LICENSE`,
  overtake: 'https://www.overtake.gg/downloads/acevoperf.86467/',
};

export const version = '0.10.2';
export const tagline = ['A performance mod', 'for Assetto Corsa EVO'] as const;
export const lede = 'Improves FPS, reduces stutter and fixes the missing roads and buildings in free roam.';

/** An address on this site, wherever it is served from. */
export const page = (path: string) => `${import.meta.env.BASE_URL.replace(/\/$/, '')}/${path}`;

/**
 * Five places of one drive at the highest settings, in the order one passes them. The FPS are those of the two seconds
 * around each picture, and `rest` is where the cut comes to stand, in percent from the left.
 */
export const places = [
  { id: 'houses', name: 'Edge of town', what: 'The houses on both sides of the road are missing.', normal: 42, mod: 58, rest: 50 },
  { id: 'hotel', name: 'Hotel', what: 'The hotel is gone, except for a few stones floating in the air.', normal: 52, mod: 65, rest: 50 },
  { id: 'bridge', name: 'Bridge', what: 'The walls are missing, with water in their place.', normal: 50, mod: 70, rest: 50 },
  { id: 'pavement', name: 'Race track', what: 'The pavement, railings and street lights are missing.', normal: 51, mod: 67, rest: 54 },
  { id: 'lane', name: 'Roundabout', what: 'The road is buried under the terrain.', normal: 41, mod: 58, rest: 50 },
] as const;

/** Four drives, each number as [normal, with the mod, gain in percent]. The gain is the measured one, so it can differ by one from what the rounded numbers give. */
export const drives = [
  { name: 'Free roam', fps: [60, 80, 33], low: [37, 59, 59] },
  { name: 'Night and rain', fps: [50, 61, 22], low: [31, 47, 52] },
  { name: 'Highest settings', fps: [38, 49, 29], low: [17, 37, 117] },
  { name: '28-car race', fps: [75, 87, 15], low: [57, 63, 10] },
] as const;
