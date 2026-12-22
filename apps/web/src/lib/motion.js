import { cubicOut } from 'svelte/easing';

// Shared motion tokens. JS transitions (svelte/transition) don't honour CSS media queries,
// so every duration goes through dur() to respect "reduce motion".
export const easing = cubicOut;

export function reducedMotion() {
  return typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

export const dur = (ms) => (reducedMotion() ? 0 : ms);

export const DURATION = { fast: 140, base: 200, slow: 280 };
