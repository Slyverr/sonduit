import { expect, test } from 'bun:test';
import { linkTone } from '../src/lib/linktone.js';

const clean = { rttMs: 4, jitterMs: 1, lossPct: 0 };

test('tone follows the worst of round trip, jitter and loss', () => {
  expect(linkTone(null)).toBe('muted');
  expect(linkTone(clean)).toBe('success');
  expect(linkTone({ ...clean, rttMs: 30 })).toBe('warning');
  expect(linkTone({ ...clean, jitterMs: 15 })).toBe('warning');
  expect(linkTone({ ...clean, lossPct: 5 })).toBe('danger');
});
