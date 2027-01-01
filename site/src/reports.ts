// The technical reports on bugs of the game, the most severe first. Each has its own page, and its fix links to it
import type { MarkdownInstance } from 'astro';

export interface Report {
  title: string;
  summary: string;
  /** The day the cause was found, and the versions of the game that have it. */
  found: string;
  version: string;
  /** The names its fixes have in the settings file. */
  fixes: string[];
  /** Addresses in the exe and what is there. */
  code: [string, string][];
  /** What the text refers to by number, each with its title, its address and what it says. */
  references: [string, string, string][];
}

const order = [
  'deadlock-when-leaving-free-roam',
  'gpu-crash-caused-by-deleted-textures',
  'cars-thrown-into-the-air-on-grass',
  'terrain-visible-through-the-road',
  'irregular-traffic-on-servers',
  'frame-time-spikes-when-vram-is-released',
  'blurry-signs-at-high-speed',
  'ineffective-occlusion-culling',
];

const files = import.meta.glob<MarkdownInstance<Report>>('./reports/*.md', { eager: true });

export const reports = order.map((slug) => {
  const file = files[`./reports/${slug}.md`];
  if (!file) throw new Error(`There is no report ${slug}`);
  return { slug, path: `reports/${slug}/`, ...file.frontmatter, Content: file.Content };
});
if (reports.length !== Object.keys(files).length) throw new Error('A report is missing in the order of reports.ts');

const day = new Intl.DateTimeFormat('en', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });
export const dateOf = (found: string) => day.format(new Date(found));
