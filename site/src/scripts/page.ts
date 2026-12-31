// What the whole page shares, the header, the sections that come in, the lit line and the scrollbar

export function setUpHeader() {
  const header = document.querySelector<HTMLElement>('.header')!;
  const scrolled = () => header.toggleAttribute('data-scrolled', window.scrollY > 0);
  window.addEventListener('scroll', scrolled, { passive: true });
  scrolled();
}

/** Marks everything that comes in as seen, once, a little above the lower edge. */
export function setUpReveal() {
  if (!document.documentElement.classList.contains('motion')) return;
  const watcher = new IntersectionObserver(
    (entries) => {
      for (const { isIntersecting, target } of entries) {
        if (!isIntersecting) continue;
        target.classList.add('seen');
        watcher.unobserve(target);
      }
    },
    { rootMargin: '0px 0px -12% 0px' },
  );
  for (const element of document.querySelectorAll('[data-reveal]')) watcher.observe(element);
}

/** Lights the fix that stands in the middle of the screen. */
export function setUpFixes() {
  const list = document.querySelector<HTMLElement>('[data-fixes]');
  if (!list || !document.documentElement.classList.contains('motion')) return;
  const items = [...list.children];
  list.setAttribute('data-lit', '');
  items[0]!.classList.add('on');
  const watcher = new IntersectionObserver(
    (entries) => {
      for (const { isIntersecting, target } of entries) if (isIntersecting) for (const item of items) item.classList.toggle('on', item === target);
    },
    { rootMargin: '-50% 0px -50% 0px' },
  );
  for (const item of items) watcher.observe(item);
}

/** Puts the page's own scrollbar in place of the browser's, for a mouse alone. A finger keeps the system's. */
export function setUpScrollbar() {
  if (!matchMedia('(hover: hover) and (pointer: fine)').matches) return;
  const page = document.scrollingElement as HTMLElement;
  const bar = document.createElement('div');
  const thumb = document.createElement('div');
  bar.className = 'scrollbar';
  thumb.className = 'scrollbar-thumb';
  bar.setAttribute('aria-hidden', 'true');
  bar.append(thumb);
  document.body.append(bar);
  document.documentElement.classList.add('own-scrollbar');

  const length = 44;
  let timer = 0;
  let travel = 0;
  let range = 0;

  const show = () => {
    bar.classList.add('visible');
    clearTimeout(timer);
    timer = window.setTimeout(() => bar.classList.remove('visible'), 900);
  };
  const place = () => {
    const height = Math.min(length, bar.clientHeight);
    range = page.scrollHeight - window.innerHeight;
    travel = bar.clientHeight - height;
    bar.hidden = range < 1;
    thumb.style.height = `${height}px`;
    thumb.style.transform = `translateY(${range > 0 ? (page.scrollTop / range) * travel : 0}px)`;
  };

  bar.addEventListener('pointerenter', show);
  bar.addEventListener('pointermove', show);
  thumb.addEventListener('pointerdown', (down) => {
    down.preventDefault();
    thumb.setPointerCapture(down.pointerId);
    bar.classList.add('dragging');
    const from = page.scrollTop;
    const move = (event: PointerEvent) => page.scrollTo({ top: from + ((event.clientY - down.clientY) / travel) * range, behavior: 'instant' });
    thumb.addEventListener('pointermove', move);
    thumb.addEventListener(
      'lostpointercapture',
      () => {
        thumb.removeEventListener('pointermove', move);
        bar.classList.remove('dragging');
        show();
      },
      { once: true },
    );
  });
  window.addEventListener(
    'scroll',
    () => {
      place();
      show();
    },
    { passive: true },
  );
  new ResizeObserver(place).observe(document.documentElement);
  place();
}
