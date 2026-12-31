/** Makes a row of buttons work and calls `chosen` with the number of the button and its value. */
export function setUpSwitcher(id: string, chosen: (at: number, value: string) => void) {
  const switcher = document.querySelector<HTMLElement>(`[data-switcher="${id}"]`);
  if (!switcher) return;
  const buttons = [...switcher.querySelectorAll<HTMLButtonElement>('button[aria-pressed]')];
  const scroller = switcher.querySelector<HTMLElement>('.scroller')!;
  const row = switcher.querySelector<HTMLElement>('.row')!;
  let at = buttons.findIndex((button) => button.getAttribute('aria-pressed') === 'true');

  const place = () => {
    const { offsetLeft: left, offsetTop: top, offsetWidth: width, offsetHeight: height } = buttons[at]!;
    row.style.setProperty('--cut', `${top}px ${row.offsetWidth - left - width}px ${row.offsetHeight - top - height}px ${left}px`);
  };
  const choose = (next: number) => {
    at = next;
    buttons.forEach((button, i) => button.setAttribute('aria-pressed', String(i === at)));
    place();
    show('smooth');
    chosen(at, buttons[at]!.dataset.value ?? '');
  };
  // Where the row is wider than the screen, the chosen one is brought to its middle
  const show = (behavior: ScrollBehavior) => {
    const button = buttons[at]!;
    scroller.scrollTo({ left: button.offsetLeft - (scroller.clientWidth - button.offsetWidth) / 2, behavior });
  };
  // Marks the edges behind which there is more, for the fade and the arrows
  const edges = () => {
    switcher.toggleAttribute('data-before', scroller.scrollLeft > 2);
    switcher.toggleAttribute('data-after', scroller.scrollLeft + scroller.clientWidth < scroller.scrollWidth - 2);
  };
  scroller.addEventListener('scroll', edges, { passive: true });
  for (const arrow of switcher.querySelectorAll<HTMLElement>('[data-more]')) {
    arrow.addEventListener('click', () => scroller.scrollBy({ left: Number(arrow.dataset.more) * scroller.clientWidth * 0.6, behavior: 'smooth' }));
  }

  buttons.forEach((button, i) => button.addEventListener('click', () => choose(i)));
  row.addEventListener('keydown', ({ key }) => {
    const way = key === 'ArrowRight' ? 1 : key === 'ArrowLeft' ? -1 : 0;
    const from = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (!way || from < 0) return;
    const to = (from + way + buttons.length) % buttons.length;
    buttons[to]!.focus();
    choose(to);
  });

  place();
  show('instant');
  requestAnimationFrame(() => requestAnimationFrame(() => switcher.setAttribute('data-ready', '')));
  const measured = new ResizeObserver(() => {
    place();
    edges();
  });
  measured.observe(row);
  measured.observe(scroller);
}

/**
 * Joins a row of buttons with the parts below it, so that one part is shown at a time. Without a script all are there.
 * Where the new part is higher or lower than the last one, what comes below glides to its new place.
 */
export function setUpTabs(id: string, partsIn: string) {
  const parts = [...document.querySelectorAll<HTMLElement>(partsIn)];
  const room = parts[0]!.parentElement!;
  setUpSwitcher(id, (at) => {
    const from = room.offsetHeight;
    parts.forEach((part, i) => part.classList.toggle('on', i === at));
    const to = room.offsetHeight;
    if (from === to || !document.documentElement.classList.contains('motion')) return;
    room.animate([{ height: `${from}px` }, { height: `${to}px` }], { duration: 380, easing: 'cubic-bezier(0.3, 0.9, 0.3, 1)' });
  });
}
