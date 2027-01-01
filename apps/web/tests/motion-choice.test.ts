import { expect, test } from 'bun:test';

// Just enough of a browser for the module, which reads the system's choice as it loads.
const listeners: (() => void)[] = [];
const system = { matches: false, addEventListener: (_: string, fn: () => void) => listeners.push(fn) };
const saved = new Map<string, string>();
const page = { dataset: {} as Record<string, string> };
(globalThis as Record<string, unknown>).$state = (value: unknown) => value;
(globalThis as Record<string, unknown>).matchMedia = () => system;
(globalThis as Record<string, unknown>).document = { documentElement: page };
(globalThis as Record<string, unknown>).localStorage = {
  getItem: (key: string) => saved.get(key) ?? null,
  setItem: (key: string, value: string) => saved.set(key, value),
};

const { motion, initMotion, setMotion } = await import('../src/lib/motion-choice.svelte.ts');

function systemReduces(on: boolean) {
  system.matches = on;
  for (const listener of listeners) listener();
}

test('follows the system until the user chooses, and again in auto', () => {
  initMotion();
  expect(page.dataset.motion).toBe('full');
  systemReduces(true);
  expect(page.dataset.motion).toBe('reduced');

  setMotion('full');
  expect(page.dataset.motion).toBe('full');
  systemReduces(false);
  setMotion('reduced');
  expect(page.dataset.motion).toBe('reduced');

  setMotion('auto');
  expect(page.dataset.motion).toBe('full');
});

test('takes up the saved choice', () => {
  saved.set('sonduit_motion', 'reduced');
  motion.choice = 'auto';
  initMotion();
  expect([motion.choice, page.dataset.motion]).toEqual(['reduced', 'reduced']);
});
