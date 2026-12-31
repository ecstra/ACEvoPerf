import { defineConfig } from 'astro/config';

export default defineConfig({
  site: 'https://ecstra.github.io',
  base: '/ACEvoPerf',
  devToolbar: { enabled: false },
  // One page, so its styles travel with it and nothing is fetched twice
  build: { inlineStylesheets: 'always' },
  // The logo and the two animations are the readme's, one folder up
  vite: { server: { fs: { allow: ['..'] } } },
});
