/**
 * The stickers can be taken with the mouse and put somewhere else. A finger is left out, since it scrolls the page. The
 * one with the switch takes all the others off and puts them back in their places, and tells `switched` which it was.
 */
export function setUpStickers(switched: (on: boolean) => void) {
  const pile = document.querySelector<HTMLElement>('[data-pile]')!;
  const home: (() => void)[] = [];
  let top = 20;
  for (const sticker of pile.querySelectorAll<HTMLElement>('[data-sticker]')) {
    let x = 0;
    let y = 0;
    let from: { x: number; y: number } | undefined;
    let carried = false;
    let still = 0;

    sticker.addEventListener('pointerdown', (event) => {
      carried = false;
      if (event.pointerType !== 'mouse' || event.button !== 0) return;
      event.preventDefault();
      sticker.setPointerCapture(event.pointerId);
      from = { x: event.clientX - x, y: event.clientY - y };
      sticker.style.zIndex = String(++top);
      sticker.toggleAttribute('data-held', true);
    });
    sticker.addEventListener('pointermove', (event) => {
      if (!from) return;
      // A hand that shakes a little while it clicks doesn't carry anything
      const to = { x: event.clientX - from.x, y: event.clientY - from.y };
      if (!carried && Math.hypot(to.x - x, to.y - y) < 5) return;
      carried = true;
      ({ x, y } = to);
      sticker.style.setProperty('--x', `${x}px`);
      sticker.style.setProperty('--y', `${y}px`);
      sticker.style.setProperty('--tip', `${Math.max(-9, Math.min(9, event.movementX * 0.7))}deg`);
      // It hangs straight again once the hand stops
      clearTimeout(still);
      still = window.setTimeout(() => sticker.style.setProperty('--tip', '0deg'), 90);
    });
    sticker.addEventListener('lostpointercapture', () => {
      from = undefined;
      sticker.style.setProperty('--tip', '0deg');
      sticker.toggleAttribute('data-held', false);
    });

    if (!sticker.hasAttribute('aria-pressed')) {
      home.push(() => {
        x = y = 0;
        for (const name of ['--x', '--y', 'z-index']) sticker.style.removeProperty(name);
      });
      continue;
    }
    sticker.addEventListener('click', () => {
      // Letting go after carrying it is a click too, and the switch stays as it is then
      if (carried) {
        carried = false;
        return;
      }
      const on = sticker.getAttribute('aria-pressed') !== 'true';
      sticker.setAttribute('aria-pressed', String(on));
      if (on) for (const goHome of home) goHome();
      pile.toggleAttribute('data-off', !on);
      switched(on);
    });
  }
}
