import path from 'node:path';
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { viteSingleFile } from 'vite-plugin-singlefile';
import pkg from './package.json' with { type: 'json' };

// One self-contained index.html, so it can be embedded as a single file.
export default defineConfig({
  plugins: [tailwindcss(), svelte(), viteSingleFile()],
  // The version and project links live in package.json only.
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
    __REPOSITORY_URL__: JSON.stringify(pkg.repository),
    __FUNDING_URLS__: JSON.stringify(pkg.funding),
  },
  resolve: { alias: { $lib: path.resolve(import.meta.dirname, 'src/lib') } },
});
