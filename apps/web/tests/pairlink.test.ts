import { expect, test } from 'bun:test';
import { formatHostPort, pairLink, parsePairLink } from '../src/lib/pairlink.ts';

const code = { address: '192.168.1.20:8765', pin: '123456', key: 'ab'.repeat(32) };

test('formats IPv4 and IPv6 host:port addresses safely', () => {
  expect(formatHostPort('192.168.1.20', 8775)).toBe('192.168.1.20:8775');
  expect(formatHostPort('fe80::1', 8775)).toBe('[fe80::1]:8775');
  expect(formatHostPort('[fe80::1]', 8775)).toBe('[fe80::1]:8775');
});

test('what the desktop puts in the code is what the phone reads', () => {
  expect(parsePairLink(pairLink(code))).toEqual(code);
  expect(parsePairLink(pairLink(code, 'sonduit-next'))).toEqual(code);
  expect(pairLink(code, 'sonduit-next').startsWith('sonduit-next://pair?')).toBe(true);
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
