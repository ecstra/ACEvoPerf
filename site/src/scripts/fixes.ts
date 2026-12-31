// The page of all fixes. The buttons at its top show those of one kind, and the list at the left marks where one is
import { setUpSwitcher } from './switcher';

export function setUpFixes() {
  const groups = [...document.querySelectorAll<HTMLElement>('[data-group]')];
  const links = [...document.querySelectorAll<HTMLAnchorElement>('[data-toc] a')];

  const mark = (at: number) => links.forEach((link, i) => link.toggleAttribute('data-current', i === at));

  // The line that decides moves from the top of the screen to its bottom as the page goes from its start to its end, so
  // the first group is marked at the start, the last one at the end, and each of the others in between
  const follow = () => {
    const range = document.documentElement.scrollHeight - innerHeight;
    const line = 160 + (range > 0 ? scrollY / range : 0) * (innerHeight - 160);
    const shown = groups.filter((group) => !group.hidden);
    const current = shown.findLast((group) => group.getBoundingClientRect().top <= line) ?? shown[0]!;
    mark(groups.indexOf(current));
  };

  // A click marks its group at once, and the ones that pass by on the way there are left out
  let held = false;
  links.forEach((link, i) =>
    link.addEventListener('click', () => {
      held = true;
      mark(i);
    }),
  );
  const release = () => (held = false);
  for (const event of ['wheel', 'touchstart', 'keydown', 'pointerdown']) addEventListener(event, release, { passive: true });
  addEventListener('scroll', () => held || follow(), { passive: true });

  setUpSwitcher('kinds', (_, kind) => {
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
    held = false;
    follow();
  });
  follow();
}
