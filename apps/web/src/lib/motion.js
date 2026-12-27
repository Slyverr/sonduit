import { cubicOut } from 'svelte/easing';
import { slide } from 'svelte/transition';

// Shared motion tokens. JS transitions (svelte/transition) don't honour CSS media queries,
// so every duration goes through dur() to respect "reduce motion".
export const easing = cubicOut;

export function reducedMotion() {
  return typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

export const dur = (ms) => (reducedMotion() ? 0 : ms);

export const DURATION = { fast: 140, base: 200, slow: 280 };

/**
 * Opens and closes something in a column, pushing what is below it. The parent's gap opens along with
 * it: `slide` alone would leave a jump of that size.
 */
export function reveal(node, { duration = DURATION.base } = {}) {
  const { css, ...rest } = slide(node, { duration: dur(duration), easing });
  const gap = parseFloat(getComputedStyle(node.parentElement).rowGap) || 0;

  return { ...rest, css: (t, u) => `${css(t, u)};opacity:${t};margin-bottom:${-gap * u}px` };
}
