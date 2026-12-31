// The two pictures share one place and a pair of buttons, and the cut in each follows the slider that lies over it

/** Sets the cut to a share of its way, from 0, all of it the mod, to 100, all of it the normal game. */
function place(cut: HTMLElement, value: number) {
  // The cut leans, so its middle has to pass both edges by half of that before one side is all to see
  const lean = parseFloat(getComputedStyle(cut).getPropertyValue('--k'));
  cut.style.setProperty('--s', `${(value * (100 + lean)) / 100 - lean / 2}%`);
}

/** Lets the cut glide from the right edge to the middle once, to show that it moves. */
function glide(cut: HTMLElement, slider: HTMLInputElement) {
  const began = performance.now();
  const step = (now: number) => {
    if (slider.dataset.held) return;
    const t = Math.min(1, (now - began) / 1500);
    const eased = 1 - (1 - t) ** 4;
    slider.value = String(92 - 42 * eased);
    place(cut, Number(slider.value));
    if (t < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

export function setUpDifference() {
  const section = document.querySelector<HTMLElement>('[data-pairs]');
  if (!section) return;
  const moving = document.documentElement.classList.contains('motion');
  const pairs = [...section.querySelectorAll<HTMLElement>('[data-pair]')];
  const tabs = section.querySelector<HTMLElement>('[data-tabs]')!;
  const buttons = [...tabs.querySelectorAll<HTMLButtonElement>('button')];

  for (const pair of pairs) {
    const cut = pair.querySelector<HTMLElement>('.cut')!;
    const slider = pair.querySelector<HTMLInputElement>('input')!;
    slider.addEventListener('input', () => {
      slider.dataset.held = 'true';
      place(cut, Number(slider.value));
    });
    if (moving) place(cut, 92);
  }

  const shown = new Set<HTMLElement>();
  const show = (id: string) => {
    for (const button of buttons) button.setAttribute('aria-pressed', String(button.dataset.tab === id));
    for (const pair of pairs) {
      const on = pair.dataset.pair === id;
      pair.toggleAttribute('data-on', on);
      if (!on || shown.has(pair) || !moving || !section.hasAttribute('data-near')) continue;
      shown.add(pair);
      glide(pair.querySelector<HTMLElement>('.cut')!, pair.querySelector<HTMLInputElement>('input')!);
    }
  };

  tabs.hidden = false;
  pairs[0]!.parentElement!.setAttribute('data-tabbed', '');
  for (const button of buttons) button.addEventListener('click', () => show(button.dataset.tab!));
  show(pairs[0]!.dataset.pair!);

  const near = new IntersectionObserver(
    ([entry]) => {
      if (!entry!.isIntersecting) return;
      near.disconnect();
      section.setAttribute('data-near', '');
      show(buttons.find((button) => button.getAttribute('aria-pressed') === 'true')!.dataset.tab!);
    },
    { threshold: 0.45 },
  );
  near.observe(pairs[0]!);
}
