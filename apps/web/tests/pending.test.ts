import { describe, expect, test } from 'bun:test';
import { createPending } from '../src/lib/desktop/pending.ts';

const reported = [{ id: 'a', micGain: 1, allowMic: true }];

describe('pending device changes', () => {
  test('cover what the host reports until it answers', () => {
    const pending = createPending();
    pending.add('a', { micGain: 1.5 });
    expect(pending.applyTo(reported)[0]).toEqual({ id: 'a', micGain: 1.5, allowMic: true });
    pending.settle('a', { micGain: 1.5 });
    expect(pending.applyTo(reported)).toEqual(reported);
  });

  test('keep a newer change made while an older one was being sent', () => {
    const pending = createPending();
    pending.add('a', { micGain: 1.5 });
    const sent = pending.get('a')!;
    pending.add('a', { micGain: 1.8, allowMic: false });
    pending.settle('a', sent);
    expect(pending.get('a')).toEqual({ micGain: 1.8, allowMic: false });
  });
});
