// The logo as rows of small slanted strokes, with waves rolling through it from the left to the right. Each part keeps its
// colour, and where a wave passes, its strokes grow wide and light up. The rows lean as much as the logo does, so every
// edge of it lies between two strokes

type Colour = [number, number, number];
/** `rest` is how much of its light a part keeps between two waves, more for the darker ones, which would be gone otherwise. */
type Part = { first: number; count: number; colour: Colour; rest: number };

const slant = Math.tan((13 * Math.PI) / 180);
const ground: Colour = [6, 8, 11];
const column = 25;
const row = 45;
const columns = 21;
const rows = 8;

const parts: Part[] = [
  { first: 0, count: 1, colour: [84, 88, 102], rest: 0.8 },
  { first: 2, count: 2, colour: [154, 158, 171], rest: 0.65 },
  { first: 5, count: 3, colour: [214, 43, 50], rest: 0.6 },
  { first: 9, count: 12, colour: [255, 255, 255], rest: 0.5 },
];
/** How round the corners of the white part are. The other three are too narrow for it to show. */
const round = 62;

const height = rows * row;
/** What stays empty at the left and, since the corner is round, at the right, so the logo touches both sides. */
const empty = { left: 3, right: 14 };
const width = columns * column + slant * height - empty.left - empty.right;

/** Zero to one, slow at both ends. */
const ease = (value: number) => {
  const t = Math.max(0, Math.min(1, value));
  return t * t * (3 - 2 * t);
};

/** Every stroke with its middle, its colour and how much of it is left, which is less at the corners of the white part. */
const strokes = parts.flatMap(({ first, count, colour, rest }) =>
  Array.from({ length: rows * count }, (_, n) => {
    const across = (n % count) + 0.5;
    const down = Math.floor(n / count) + 0.5;
    const half = { x: (count * column) / 2, y: height / 2 };
    const corner = count > 3 ? round : 0;
    const x = Math.max(0, Math.abs(across * column - half.x) - half.x + corner);
    const y = Math.max(0, Math.abs(down * row - half.y) - half.y + corner);
    const size = corner ? ease((corner - Math.hypot(x, y)) / 16) : 1;
    return { x: (first + across) * column + (height - down * row) * slant - empty.left, y: down * row, colour, rest, size };
  }),
).filter(({ size }) => size > 0.3);

/** One stroke around its middle, leaning like the logo's, with round corners. */
function draw(context: CanvasRenderingContext2D, x: number, y: number, wide: number, high: number) {
  const lean = (slant * high) / 2;
  const w = wide / 2;
  const h = high / 2;
  const r = Math.min(w, h, 6);
  const s = slant * r;
  context.beginPath();
  context.moveTo(x + lean - w + r, y - h);
  context.lineTo(x + lean + w - r, y - h);
  context.quadraticCurveTo(x + lean + w, y - h, x + lean + w - s, y - h + r);
  context.lineTo(x - lean + w + s, y + h - r);
  context.quadraticCurveTo(x - lean + w, y + h, x - lean + w - r, y + h);
  context.lineTo(x - lean - w + r, y + h);
  context.quadraticCurveTo(x - lean - w, y + h, x - lean - w + s, y + h - r);
  context.lineTo(x + lean - w - s, y - h + r);
  context.quadraticCurveTo(x + lean - w, y - h, x + lean - w + r, y - h);
  context.fill();
}

/** Gives back what lights the logo up and puts it out again. It is out at first, and nothing is drawn then. */
export function setUpMark(): (on: boolean) => void {
  const canvas = document.querySelector<HTMLCanvasElement>('[data-mark]');
  const context = canvas?.getContext('2d');
  if (!canvas || !context) return () => {};

  const moving = document.documentElement.classList.contains('motion');
  let seen = false;
  let request = 0;
  let last = 0;
  let on = false;
  /** How far it is lit, from the left at 0 to the right at 1. */
  let lit = 0;

  function measure() {
    canvas!.width = Math.round(canvas!.clientWidth * Math.min(2, devicePixelRatio || 1));
    canvas!.height = Math.round((canvas!.width * height) / width);
  }

  function frame(now: number) {
    request = 0;
    const time = now / 1000;
    // The time of a frame can lie a little before the click that asked for it
    const passed = moving ? Math.max(0, Math.min(0.05, (now - last) / 1000)) / 0.9 : 1;
    last = now;
    lit = on ? Math.min(1, lit + passed) : Math.max(0, lit - passed);
    const scale = canvas!.width / width;
    context!.setTransform(scale, 0, 0, scale, 0, 0);
    context!.clearRect(0, 0, width, height);
    if (!lit && !on) return;
    for (const { x, y, colour, rest, size } of strokes) {
      const there = ease((lit * 1.35 - x / width) / 0.35);
      if (!there) continue;
      const phase = x / 500 + 0.15 * Math.sin(y / 170 + time * 0.42) + 0.09 * Math.sin(x / 240 - time * 0.28 + y / 300) - time * 0.17;
      const place = phase - Math.floor(phase);
      // A wave rises slowly at its tail and falls off quickly at its front. Where nothing moves, the whole logo is lit
      const swell = !moving ? 1 : place < 0.86 ? ease(place / 0.86) : 1 - ease((place - 0.86) / 0.14);
      const light = rest + (1 - rest) * swell;
      context!.fillStyle = `rgb(${colour.map((value, i) => Math.round(ground[i]! + (value - ground[i]!) * light)).join(' ')})`;
      draw(context!, x, y, 20 * (0.22 + 0.78 * swell) * size * there, 35 * size * there);
    }
    if (moving && seen) request = requestAnimationFrame(frame);
  }

  const start = () => (request ||= requestAnimationFrame(frame));

  measure();
  new ResizeObserver(() => {
    measure();
    start();
  }).observe(canvas);
  // It rests while it is out of sight
  new IntersectionObserver(([entry]) => {
    seen = entry!.isIntersecting;
    if (seen) start();
  }).observe(canvas);

  return (next) => {
    on = next;
    last = performance.now();
    start();
  };
}
