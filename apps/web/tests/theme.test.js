import { beforeEach, expect, test } from 'bun:test';

// Just enough of a browser for the module, which reads the system's theme as it loads.
const system = { matches: false, listeners: [], addEventListener: (_, fn) => system.listeners.push(fn) };
const saved = new Map();
const page = { dataset: {} };
globalThis.$state = (value) => value;
globalThis.window ??= globalThis;
globalThis.matchMedia = () => system;
const titleBar = [];
window.__TAURI__ = { core: { invoke: (command, { theme }) => titleBar.push([command, theme]) } };
globalThis.document = { documentElement: page };
globalThis.localStorage = { getItem: (key) => saved.get(key) ?? null, setItem: (key, value) => saved.set(key, value) };

const { theme, initTheme, setTheme } = await import('../src/lib/theme.svelte.js');

function systemTurns(name) {
  system.matches = name === 'light';
  for (const listener of system.listeners) listener();
}

function open(choice) {
  saved.clear();
  if (choice) saved.set('sonduit_theme', choice);
  system.listeners = [];
  theme.choice = 'auto';
  initTheme();
}

beforeEach(() => systemTurns('dark'));

test('follows the system by default, also while open', () => {
  open();
  expect(page.dataset.theme).toBe('dark');

  systemTurns('light');
  expect(page.dataset.theme).toBe('light');
  expect(theme.choice).toBe('auto');
});

test('a saved theme stays whatever the system does', () => {
  open('dark');
  systemTurns('light');
  expect(page.dataset.theme).toBe('dark');
  expect(theme.choice).toBe('dark');
});

test('the title bar gets the choice, so that in auto it follows the system by itself', () => {
  open('dark');
  expect(titleBar.at(-1)).toEqual(['set_title_bar', 'dark']);
  setTheme('auto');
  expect(titleBar.at(-1)).toEqual(['set_title_bar', 'auto']);
});

test('going back to auto follows the system again', () => {
  open('dark');
  systemTurns('light');
  setTheme('auto');
  expect(page.dataset.theme).toBe('light');

  open(saved.get('sonduit_theme'));
  expect(theme.choice).toBe('auto');
  expect(page.dataset.theme).toBe('light');
});
