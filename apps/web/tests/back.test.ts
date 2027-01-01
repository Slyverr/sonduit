import { describe, expect, test } from 'bun:test';
import { createBackStack } from '../src/lib/back.ts';

function setup() {
  const calls: (string | number)[] = [];
  const history = { pushState: () => calls.push('push'), go: (n: number) => calls.push(n) };
  const back = createBackStack(history, () => calls.push('back'));
  return { back, calls };
}

describe('createBackStack', () => {
  test('keeps one history entry per open thing, and Back closes one', () => {
    const { back, calls } = setup();
    back.sync(2);
    back.popped();
    back.sync(1);
    expect(calls).toEqual(['push', 'push', 'back']);
  });

  test('closing from the UI drops the entry without counting as Back', () => {
    const { back, calls } = setup();
    back.sync(1);
    back.sync(0);
    back.popped();
    expect(calls).toEqual(['push', -1]);
  });

  test('ignores history changes it did not make', () => {
    const { back, calls } = setup();
    back.popped();
    expect(calls).toEqual([]);
  });
});
