// Rows of small slanted strokes with waves rolling through them. Every wave has the colours of the logo, thin graphite,
// silver, red and the wide white. Towards the edges the strokes get smaller and sink into the ground until nothing is left

type Colour = [number, number, number];
type Step = { until: number; width: number; colour: Colour };

const slant = Math.tan((13 * Math.PI) / 180);
const ground: Colour = [6, 8, 11];
/** How many depths a colour has between the ground and itself. */
const depths = 16;

// From the tail of a wave to its front, where each step ends and how wide its strokes are, one being the widest
const steps: Step[] = [
  { until: 0.32, width: 0.12, colour: [38, 42, 51] },
  { until: 0.46, width: 0.28, colour: [75, 79, 92] },
  { until: 0.59, width: 0.48, colour: [154, 158, 171] },
  { until: 0.71, width: 0.7, colour: [214, 43, 50] },
  { until: 1.01, width: 1, colour: [255, 255, 255] },
];

const inks = steps.map(({ colour }) =>
  Array.from({ length: depths + 1 }, (_, depth) => `rgb(${colour.map((value, i) => Math.round(ground[i]! + ((value - ground[i]!) * depth) / depths)).join(' ')})`),
);

/** Zero to one, slow at both ends. */
const ease = (value: number) => {
  const t = Math.max(0, Math.min(1, value));
  return t * t * (3 - 2 * t);
};

/** One stroke around its middle, leaning like the logo's, with round corners. */
function stroke(path: Path2D, x: number, y: number, width: number, height: number, corner: number) {
  const lean = (slant * height) / 2;
  const w = width / 2;
  const h = height / 2;
  const r = Math.min(w, h, corner);
  const s = slant * r;
  path.moveTo(x + lean - w + r, y - h);
  path.lineTo(x + lean + w - r, y - h);
  path.quadraticCurveTo(x + lean + w, y - h, x + lean + w - s, y - h + r);
  path.lineTo(x - lean + w + s, y + h - r);
  path.quadraticCurveTo(x - lean + w, y + h, x - lean + w - r, y + h);
  path.lineTo(x - lean - w + r, y + h);
  path.quadraticCurveTo(x - lean - w, y + h, x - lean - w + s, y + h - r);
  path.lineTo(x + lean - w - s, y - h + r);
  path.quadraticCurveTo(x + lean - w, y - h, x + lean - w + r, y - h);
}

export function setUpField() {
  const canvas = document.querySelector<HTMLCanvasElement>('[data-field]');
  const context = canvas?.getContext('2d');
  if (!canvas || !context) return;

  const moving = document.documentElement.classList.contains('motion');
  const desktop = matchMedia('(min-width: 1161px)');
  const area = canvas.parentElement!;
  let width = 0;
  let height = 0;
  let density = 1;
  let scale = 1;
  let seen = false;
  let request = 0;
  let last = 0;
  // Where the mouse is, and how much the waves give way to it
  const mouse = { x: 0, y: 0, over: false, weight: 0 };

  function measure() {
    density = Math.min(2, devicePixelRatio || 1);
    width = canvas!.clientWidth;
    height = canvas!.clientHeight;
    canvas!.width = Math.round(width * density);
    canvas!.height = Math.round(height * density);
    // On a phone the strokes are finer, so a whole wave fits
    scale = desktop.matches ? 1 : Math.max(0.62, Math.min(0.9, width / 640));
  }

  function draw(now: number) {
    request = 0;
    const time = now / 1000;
    const wide = desktop.matches;
    mouse.weight += ((mouse.over ? 1 : 0) - mouse.weight) * (1 - Math.exp(-Math.min(0.05, (now - last) / 1000) * 3));
    last = now;

    const column = 25 * scale;
    const row = 45 * scale;
    const paths = new Map<number, Path2D>();
    for (let y = row / 2; y < height; y += row) {
      for (let i = -2; i * column < width + 60; i++) {
        const x = i * column - (y - height / 2) * slant;
        const a = x / scale;
        const b = y / scale;

        const shore = (34 * Math.sin(a / 210 + time * 0.35) + 20 * Math.sin(a / 97 - time * 0.22)) * 0.7 * scale;
        const side = wide ? ease((x - width / 2 + 70 - 0.5 * Math.abs(y - height / 2)) / 330) : 1;
        const there = side * ease((y + shore - 4) / (height * (wide ? 0.27 : 0.34))) * ease((height - y - shore - 8) / (height * (wide ? 0.29 : 0.36)));
        const depth = Math.round(ease((there + 0.04) / 0.8) * depths);
        if (there < 0.02 || !depth) continue;

        const pull = mouse.weight * Math.exp(-((x - mouse.x) ** 2 + (y - mouse.y) ** 2) / 24000) * 0.5;
        const phase = a / 500 + 0.15 * Math.sin(b / 170 + time * 0.42) + 0.09 * Math.sin(a / 240 - time * 0.28 + b / 300) - time * 0.17 - pull;
        const place = phase - Math.floor(phase);
        const at = steps.findIndex(({ until }) => place < until);
        const front = at === steps.length - 1 ? 1 - 0.82 * ease((place - 0.88) / 0.12) : 1;

        const key = at * 100 + depth;
        let path = paths.get(key);
        if (!path) paths.set(key, (path = new Path2D()));
        stroke(path, x, y, Math.max(1.6 * scale, 19 * scale * steps[at]!.width * front * (0.25 + 0.75 * there)), 35 * scale * (0.16 + 0.84 * there), 6 * scale);
      }
    }

    context!.setTransform(density, 0, 0, density, 0, 0);
    context!.clearRect(0, 0, width, height);
    for (const [key, path] of paths) {
      context!.fillStyle = inks[Math.floor(key / 100)]![key % 100]!;
      context!.fill(path);
    }
    if (moving && seen) request = requestAnimationFrame(draw);
  }

  const start = () => (request ||= requestAnimationFrame(draw));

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

  if (!moving) return;
  area.addEventListener('pointermove', (event) => {
    if (event.pointerType !== 'mouse') return;
    const box = canvas.getBoundingClientRect();
    mouse.x = event.clientX - box.left;
    mouse.y = event.clientY - box.top;
    mouse.over = true;
  });
  area.addEventListener('pointerleave', () => (mouse.over = false));
}
