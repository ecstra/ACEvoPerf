/** Makes a row of buttons work and calls `chosen` with the number of the button and its value. */
export function setUpSwitcher(id: string, chosen: (at: number, value: string) => void) {
  const switcher = document.querySelector<HTMLElement>(`[data-switcher="${id}"]`);
  if (!switcher) return;
  const buttons = [...switcher.querySelectorAll<HTMLButtonElement>('button')];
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
    switcher.scrollTo({ left: button.offsetLeft - (switcher.clientWidth - button.offsetWidth) / 2, behavior });
  };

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
  new ResizeObserver(place).observe(row);
}

/** Joins a row of buttons with the parts below it, so that one part is shown at a time. Without a script all are there. */
export function setUpTabs(id: string, partsIn: string) {
  const parts = [...document.querySelectorAll<HTMLElement>(partsIn)];
  setUpSwitcher(id, (at) => parts.forEach((part, i) => part.classList.toggle('on', i === at)));
}
