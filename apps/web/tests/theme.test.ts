import { beforeEach, expect, test } from 'bun:test';

// Just enough of a browser for the module, which reads the system's theme as it loads.
let listeners: (() => void)[] = [];
const system = { matches: false, addEventListener: (_: string, fn: () => void) => listeners.push(fn) };
const saved = new Map<string, string>();
const page = { dataset: {} as Record<string, string> };
const globals = globalThis as Record<string, unknown>;
globals.$state = (value: unknown) => value;
globals.window ??= globalThis;
globals.matchMedia = () => system;
const titleBar: [string, unknown][] = [];
(globals.window as Record<string, unknown>).__TAURI__ = {
  core: {
    invoke: (command: string, args: { theme?: unknown }) => (titleBar.push([command, args.theme]), Promise.resolve()),
  },
};
globals.document = { documentElement: page };
globals.localStorage = {
  getItem: (key: string) => saved.get(key) ?? null,
  setItem: (key: string, value: string) => saved.set(key, value),
};

const { theme, initTheme, setTheme } = await import('../src/lib/theme.svelte.ts');

function systemTurns(name: string) {
  system.matches = name === 'light';
  for (const listener of listeners) listener();
}

function open(choice?: string) {
  saved.clear();
  if (choice) saved.set('sonduit_theme', choice);
  listeners = [];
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
