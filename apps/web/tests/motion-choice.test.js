import { expect, test } from 'bun:test';

// Just enough of a browser for the module, which reads the system's choice as it loads.
const system = { matches: false, listeners: [], addEventListener: (_, fn) => system.listeners.push(fn) };
const saved = new Map();
const page = { dataset: {} };
globalThis.$state = (value) => value;
globalThis.matchMedia = () => system;
globalThis.document = { documentElement: page };
globalThis.localStorage = { getItem: (key) => saved.get(key) ?? null, setItem: (key, value) => saved.set(key, value) };

const { motion, initMotion, setMotion } = await import('../src/lib/motion-choice.svelte.js');

function systemReduces(on) {
  system.matches = on;
  for (const listener of system.listeners) listener();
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
