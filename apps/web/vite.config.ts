import path from 'node:path';
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { viteSingleFile } from 'vite-plugin-singlefile';
import pkg from './package.json' with { type: 'json' };

// A build under development shows its own logo and version: SONDUIT_LOGO names the file that
// stands in, SONDUIT_VERSION what it calls itself.
const logo = process.env.SONDUIT_LOGO;
const version = process.env.SONDUIT_VERSION || pkg.version;
const pairScheme = process.env.SONDUIT_VARIANT === 'Next' || process.env.SONDUIT_TEST === '1' ? 'sonduit-next' : 'sonduit';

// One self-contained index.html, so it can be embedded as a single file.
export default defineConfig({
  plugins: [tailwindcss(), svelte(), viteSingleFile()],
  // The version and project links live in package.json only.
  define: {
    __APP_VERSION__: JSON.stringify(version),
    __PAIR_SCHEME__: JSON.stringify(pairScheme),
    __REPOSITORY_URL__: JSON.stringify(pkg.repository),
    __FUNDING_URL__: JSON.stringify(pkg.funding),
  },
  resolve: {
    alias: [
      { find: '$lib', replacement: path.resolve(import.meta.dirname, 'src/lib') },
      ...(logo ? [{ find: /^.*\/sonduit-logo\.svg$/, replacement: path.resolve(import.meta.dirname, logo) }] : []),
    ],
  },
});
