import { expect, test } from 'bun:test';
import { poll } from '../src/lib/poll.ts';

const settled = () => new Promise((resolve) => setTimeout(resolve));

test('waking runs the task at once, but never twice at a time or after stopping', async () => {
  let runs = 0;
  let finish: (() => void) | undefined;
  const stop = poll(
    () => (runs++, new Promise<void>((resolve) => (finish = resolve))),
    () => 60_000
  );
  stop.wake();
  expect(runs).toBe(1);

  finish?.();
  await settled();
  stop.wake();
  stop.wake();
  expect(runs).toBe(2);

  finish?.();
  await settled();
  stop();
  stop.wake();
  expect(runs).toBe(2);
});
