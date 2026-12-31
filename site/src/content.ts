// What the page says, in one place. The numbers and the wording are the readme's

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

export const tagline = ['A performance mod', 'for Assetto Corsa EVO'] as const;
export const lede = 'More FPS and less stutter, and the missing roads and buildings are back.';

/** Two moments of a drive, with the FPS of that moment, normal and with the mod. */
export const moments = [
  { id: 'bridge', name: 'The bridge', normal: 50, mod: 70, alt: 'A bridge in Nürburg. In the normal game its walls are missing, with ACEvoPerf it is complete.' },
  { id: 'road', name: 'The road', normal: 48, mod: 61, alt: 'A street in Nürburg. In the normal game it is buried under gravel and tyres hang in the air, with ACEvoPerf its road and houses are there.' },
] as const;

/** Four drives, each with [normal, with the mod, gain in percent]. */
export const drives = [
  { name: 'Free roam', where: 'Day', fps: [60, 80, 33], low: [37, 59, 59] },
  { name: 'Free roam', where: 'Night, heavy rain', fps: [50, 61, 22], low: [31, 47, 52] },
  { name: 'Free roam', where: 'Highest settings', fps: [38, 49, 29], low: [17, 37, 117] },
  { name: 'Race', where: '28 cars, day', fps: [75, 87, 15], low: [57, 63, 10] },
] as const;

export const fixes = [
  { name: 'Stutter on busy servers', how: 'The cars of players who leave are removed in the background, and traffic online drives smoothly.' },
  { name: 'Blurry roads, signs and textures', how: 'What you are looking at loads first, and it stays sharp when you change the graphics settings.' },
  { name: 'Traffic that shakes or jumps', how: 'The cars around you move smoothly and no longer jump when they get close.' },
  { name: 'Grass that throws your car into the air', how: 'You can leave the road without taking off.' },
  { name: 'Slow map and menus', how: 'The map runs at a higher frame rate, and opening the pause menu stutters less.' },
  { name: 'The freeze when you leave free roam', how: 'You get back to the menu without the game hanging.' },
] as const;

export const version = '0.10.2';
