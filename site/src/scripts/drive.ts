// The drive through Nürburg. The picture stays while one scrolls from place to place, and in each the cut sweeps in from
// the right, so what is missing is seen first and then comes back

const moving = () => document.documentElement.classList.contains('motion');

function place(cut: HTMLElement, value: number) {
  cut.style.setProperty('--s', `${value}%`);
  cut.querySelector('input')!.value = String(value);
}

/** Shows the normal game for a moment and lets the mod sweep in up to where the cut rests. */
function sweep(cut: HTMLElement) {
  if (cut.dataset.swept) return;
  cut.dataset.swept = 'true';
  const rest = Number(cut.dataset.rest);
  const began = performance.now() + 650;
  const step = (now: number) => {
    if (cut.dataset.held) return;
    const t = Math.max(0, Math.min(1, (now - began) / 1700));
    // Slow at both ends
    place(cut, 100 - (100 - rest) * (t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2));
    if (t < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

export function setUpDrive() {
  const story = document.querySelector<HTMLElement>('[data-story]');
  if (!story) return;

  for (const cut of story.querySelectorAll<HTMLElement>('[data-cut]')) {
    const slider = cut.querySelector('input')!;
    slider.addEventListener('input', () => {
      cut.dataset.held = 'true';
      place(cut, Number(slider.value));
    });
    if (moving()) place(cut, 100);
  }

  // Beside the pictures, the place in the middle of the screen is the one shown
  const steps = [...story.querySelectorAll<HTMLElement>('ol > li')];
  const pictures = [...story.querySelectorAll<HTMLElement>('.stage > div')];
  const middle = new IntersectionObserver(
    (entries) => {
      for (const { isIntersecting, target } of entries) {
        if (!isIntersecting) continue;
        const at = steps.indexOf(target as HTMLElement);
        steps.forEach((step, i) => step.classList.toggle('on', i === at));
        pictures.forEach((picture, i) => picture.classList.toggle('on', i === at));
      }
    },
    { rootMargin: '-50% 0px -50% 0px' },
  );
  for (const step of steps) middle.observe(step);

  if (!moving()) return;
  const seen = new IntersectionObserver(
    (entries) => {
      for (const { isIntersecting, target } of entries) if (isIntersecting && getComputedStyle(target).visibility === 'visible') sweep(target as HTMLElement);
    },
    { threshold: 0.6 },
  );
  for (const cut of story.querySelectorAll<HTMLElement>('[data-cut]')) seen.observe(cut);
  // A picture of the stage lies in the same place as the others, so it is seen when its turn comes and not when it comes into view
  new MutationObserver(() => {
    const box = pictures[0]!.getBoundingClientRect();
    if (box.top > innerHeight * 0.6 || box.bottom < innerHeight * 0.4) return;
    const shown = pictures.find((picture) => picture.classList.contains('on'))?.querySelector<HTMLElement>('[data-cut]');
    if (shown) sweep(shown);
  }).observe(story.querySelector('.stage')!, { subtree: true, attributeFilter: ['class'] });
}
