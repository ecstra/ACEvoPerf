// The FPS as rev meters. A row of lights goes on from the left, grey up to what the normal game has and red for what the
// mod adds, and the number counts along
import { setUpSwitcher } from './switcher';

/** Where the needle goes next, how long it takes and whether it arrives gently or starts gently as well. */
type Move = { to: number; ms: number; ease: (t: number) => number };

const arrive = (t: number) => 1 - (1 - t) ** 3;
const glide = (t: number) => t * t * (3 - 2 * t);

export function setUpMeters() {
  const drives = [...document.querySelectorAll<HTMLElement>('[data-drive]')];
  const moving = document.documentElement.classList.contains('motion');

  const meters = drives.map((drive) =>
    [...drive.querySelectorAll<HTMLElement>('[data-meter]')].map((row) => {
      const lights = [...row.querySelectorAll<HTMLElement>('i')];
      const number = row.querySelector<HTMLElement>('b')!;
      const [normal, mod] = [Number(row.dataset.normal), Number(row.dataset.mod)];
      return {
        row,
        normal,
        mod,
        show(value: number) {
          const on = Math.round(Math.max(0, Math.min(lights.length, value)));
          lights.forEach((light, i) => light.classList.toggle('lit', i < on));
          number.textContent = String(on);
        },
      };
    }),
  );

  /** The value each row stands at, the FPS and the 1% low, so the next drive goes on from there. */
  const values = [0, 0];
  let run = 0;

  /** Moves the needles of a drive one move after the other. A new run ends the one before. */
  function rev(at: number, moves: (normal: number, mod: number) => Move[]) {
    const mine = ++run;
    meters[at]!.forEach((meter, line) => {
      const way = moves(meter.normal, meter.mod);
      let from = values[line]!;
      let began = performance.now();
      meter.row.toggleAttribute('data-running', true);
      const frame = (now: number) => {
        if (run !== mine) return;
        const move = way[0]!;
        const t = Math.min(1, Math.max(0, (now - began) / move.ms));
        values[line] = from + (move.to - from) * move.ease(t);
        meter.show(values[line]!);
        if (t === 1) {
          from = move.to;
          began = now;
          way.shift();
        }
        if (way.length) requestAnimationFrame(frame);
        else meter.row.toggleAttribute('data-running', false);
      };
      meter.show(from);
      requestAnimationFrame(frame);
    });
  }

  setUpSwitcher('drives', (at) => {
    drives.forEach((drive, i) => drive.classList.toggle('on', i === at));
    if (!moving) return;
    // As on a change of gear, the revs drop and climb again
    rev(at, (normal, mod) => [
      { to: normal * 0.55, ms: 220, ease: glide },
      { to: mod + 2, ms: 620, ease: arrive },
      { to: mod, ms: 200, ease: glide },
    ]);
  });

  if (!moving) return;
  for (const { row, show } of meters.flat()) {
    show(0);
    row.toggleAttribute('data-running', true);
  }
  const watcher = new IntersectionObserver(
    ([entry]) => {
      if (!entry!.isIntersecting) return;
      watcher.disconnect();
      const at = drives.findIndex((drive) => drive.classList.contains('on'));
      // Up to what the normal game does, a short dip as between two gears, and on into the red
      rev(at, (normal, mod) => [
        { to: normal, ms: 800, ease: arrive },
        { to: normal * 0.84, ms: 170, ease: glide },
        { to: mod + 2, ms: 560, ease: arrive },
        { to: mod, ms: 220, ease: glide },
      ]);
    },
    { threshold: 0.5 },
  );
  watcher.observe(drives[0]!.parentElement!);
}
