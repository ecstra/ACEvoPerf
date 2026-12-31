// The page of all fixes. The buttons at its top show those of one kind, and the list at the left marks where one is

export function setUpFixes() {
  const kinds = document.querySelector<HTMLElement>('[data-kinds]')!;
  const buttons = [...kinds.querySelectorAll<HTMLButtonElement>('button')];
  const groups = [...document.querySelectorAll<HTMLElement>('[data-group]')];
  const links = [...document.querySelectorAll<HTMLAnchorElement>('[data-toc] a')];

  const show = (kind: string) => {
    for (const button of buttons) button.setAttribute('aria-pressed', String(button.dataset.kind === kind));
    groups.forEach((group, i) => {
      let left = 0;
      for (const fix of group.querySelectorAll<HTMLElement>('[data-effects]')) {
        fix.hidden = kind !== '' && !fix.dataset.effects!.split(' ').includes(kind);
        if (!fix.hidden) left++;
      }
      group.hidden = left === 0;
      links[i]!.hidden = left === 0;
      links[i]!.querySelector('span')!.textContent = String(left);
    });
    mark();
  };

  const mark = () => {
    const shown = groups.filter((group) => !group.hidden);
    const end = innerHeight + scrollY >= document.documentElement.scrollHeight - 2;
    const at = (!end && shown.findLast((group) => group.getBoundingClientRect().top < innerHeight * 0.35)) || (end ? shown.at(-1) : shown[0]);
    groups.forEach((group, i) => links[i]!.toggleAttribute('data-current', group === at));
  };

  for (const button of buttons) button.addEventListener('click', () => show(button.dataset.kind!));
  kinds.hidden = false;
  addEventListener('scroll', mark, { passive: true });
  mark();
}
