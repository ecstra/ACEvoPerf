/** Joins a row of buttons with the parts below it, so that one part is shown at a time. Without a script all are there. */
export function setUpTabs(buttonsIn: string, partsIn: string) {
  const row = document.querySelector<HTMLElement>(buttonsIn);
  const parts = [...document.querySelectorAll<HTMLElement>(partsIn)];
  if (!row || !parts.length) return;
  const buttons = [...row.querySelectorAll<HTMLButtonElement>('button')];
  const show = (at: number) => {
    buttons.forEach((button, i) => button.setAttribute('aria-pressed', String(i === at)));
    parts.forEach((part, i) => part.classList.toggle('on', i === at));
  };
  buttons.forEach((button, i) => button.addEventListener('click', () => show(i)));
  row.addEventListener('keydown', ({ key }) => {
    const way = key === 'ArrowRight' ? 1 : key === 'ArrowLeft' ? -1 : 0;
    const from = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (!way || from < 0) return;
    const to = (from + way + buttons.length) % buttons.length;
    buttons[to]!.focus();
    show(to);
  });
  row.hidden = false;
  // Where the row is wider than the screen, the one that is open at first is brought into view
  const open = buttons.find((button) => button.getAttribute('aria-pressed') === 'true')!;
  row.scrollLeft = open.offsetLeft - row.offsetLeft - (row.clientWidth - open.offsetWidth) / 2;
  parts[0]!.parentElement!.setAttribute('data-tabbed', '');
}
