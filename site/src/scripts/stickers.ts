/**
 * The stickers can be taken with the mouse and put somewhere else. A finger is left out, since it scrolls the page. They
 * are off at first. The button in the header puts all of them on in their places or takes them off, and `switched` is told
 * which it was. An address that ends in #stickers comes from the button on another page and has them on from the start.
 */
export function setUpStickers(switched: (on: boolean) => void) {
  const pile = document.querySelector<HTMLElement>('[data-pile]')!;
  const button = document.querySelector<HTMLElement>('[data-stickers]')!;
  const home: (() => void)[] = [];
  let top = 20;
  for (const sticker of pile.querySelectorAll<HTMLElement>('[data-sticker]')) {
    let x = 0;
    let y = 0;
    let from: { x: number; y: number } | undefined;
    let carried = false;
    let still = 0;

    sticker.addEventListener('pointerdown', (event) => {
      if (event.pointerType !== 'mouse' || event.button !== 0) return;
      event.preventDefault();
      sticker.setPointerCapture(event.pointerId);
      from = { x: event.clientX - x, y: event.clientY - y };
      carried = false;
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
    home.push(() => {
      x = y = 0;
      for (const name of ['--x', '--y', 'z-index']) sticker.style.removeProperty(name);
    });
  }

  let on = false;
  const show = () => {
    if (on) for (const goHome of home) goHome();
    pile.toggleAttribute('data-off', !on);
    switched(on);
  };
  // The button is there all the way down the page, so the stickers wait until the hero is back in view
  const arrival = new IntersectionObserver(
    ([entry]) => {
      if (!entry!.isIntersecting) return;
      arrival.disconnect();
      show();
    },
    { threshold: 0.5 },
  );
  const turn = () => {
    on = !on;
    button.setAttribute('aria-pressed', String(on));
    arrival.disconnect();
    if (!on) {
      show();
      return;
    }
    window.scrollTo({ top: 0 });
    arrival.observe(pile);
  };
  button.addEventListener('click', turn);
  if (location.hash === '#stickers') {
    history.replaceState(null, '', location.pathname);
    turn();
  }
}
