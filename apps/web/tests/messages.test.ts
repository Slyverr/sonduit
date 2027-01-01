import { beforeEach, expect, test } from 'bun:test';

import type { AppMessage } from '../src/lib/messages.svelte.ts';

(globalThis as Record<string, unknown>).$state = Object.assign((value: unknown) => value, {
  raw: (value: unknown) => value,
});
const { messages } = await import('../src/lib/messages.svelte.ts');

const texts = () => messages.shown.map(({ text }) => text);

beforeEach(() => {
  messages.say('link', []);
  messages.say('host', []);
});

test('shows what every part of the app says, until it stops', () => {
  messages.say('link', [{ tone: 'info', text: 'a' }]);
  messages.say('host', [{ tone: 'danger', text: 'b' }]);
  expect(texts()).toEqual(['a', 'b']);
  messages.say('link', []);
  expect(texts()).toEqual(['b']);
});

test('a closed message stays away while it holds, and may come again', () => {
  const said: AppMessage[] = [{ tone: 'info', text: 'a' }];
  messages.say('link', said);
  messages.close('a');
  messages.say('link', [...said, { tone: 'info', text: 'b' }]);
  expect(texts()).toEqual(['b']);

  messages.say('link', []);
  messages.say('link', said);
  expect(texts()).toEqual(['a']);
});
