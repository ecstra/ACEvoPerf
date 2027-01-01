// The list of pages for search engines
import type { APIRoute } from 'astro';
import { page } from '../content';
import { reports } from '../reports';

const pages = ['', 'fixes/', 'reports/', ...reports.map(({ path }) => path)];

export const GET: APIRoute = ({ site }) => {
  const urls = pages.map((path) => `  <url>\n    <loc>${new URL(page(path), site)}</loc>\n  </url>`);
  const text = `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.join('\n')}\n</urlset>\n`;
  return new Response(text, { headers: { 'content-type': 'application/xml' } });
};
