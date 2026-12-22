import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { viteSingleFile } from 'vite-plugin-singlefile';

// One self-contained index.html, so it can be embedded as a single file.
export default defineConfig({
  plugins: [svelte(), viteSingleFile()],
});
