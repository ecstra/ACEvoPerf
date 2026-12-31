/** The stickers can be taken with the mouse and put somewhere else. A finger is left out, since it scrolls the page. */
export function setUpStickers() {
  let top = 20;
  for (const sticker of document.querySelectorAll<HTMLElement>('[data-sticker]')) {
    let x = 0;
    let y = 0;
    let from: { x: number; y: number } | undefined;

    sticker.addEventListener('pointerdown', (event) => {
      if (event.pointerType !== 'mouse' || event.button !== 0) return;
      event.preventDefault();
      sticker.setPointerCapture(event.pointerId);
      from = { x: event.clientX - x, y: event.clientY - y };
      sticker.style.zIndex = String(++top);
      sticker.toggleAttribute('data-held', true);
    });
    sticker.addEventListener('pointermove', (event) => {
      if (!from) return;
      x = event.clientX - from.x;
      y = event.clientY - from.y;
      sticker.style.setProperty('--x', `${x}px`);
      sticker.style.setProperty('--y', `${y}px`);
      sticker.style.setProperty('--tip', `${Math.max(-9, Math.min(9, event.movementX * 0.7))}deg`);
    });
    sticker.addEventListener('lostpointercapture', () => {
      from = undefined;
      sticker.style.setProperty('--tip', '0deg');
      sticker.toggleAttribute('data-held', false);
    });
  }
}
