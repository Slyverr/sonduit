import { expect, test } from 'bun:test';
import { pairLink, parsePairLink } from '../src/lib/pairlink.js';

const code = { address: '192.168.1.20:8765', pin: '123456', key: 'ab'.repeat(32) };

test('what the desktop puts in the code is what the phone reads', () => {
  expect(parsePairLink(pairLink(code))).toEqual(code);
});

test('incomplete, malformed and foreign links are refused', () => {
  for (const bad of [
    null,
    'https://example.com/?pin=123456',
    pairLink({ ...code, pin: '12' }),
    pairLink({ ...code, key: 'nope' }),
    pairLink({ ...code, address: 'evil.example/path' }),
    'sonduit://pair?host=10.0.0.1',
  ]) {
    expect(parsePairLink(bad)).toBeNull();
  }
});
