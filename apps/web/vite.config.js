import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { viteSingleFile } from 'vite-plugin-singlefile';

// One self-contained index.html, so the host can embed the whole UI.
export default defineConfig({
  plugins: [svelte(), viteSingleFile()],
});
