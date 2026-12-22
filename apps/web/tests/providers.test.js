import { expect, test } from 'bun:test';
import { providerName } from '../src/lib/providers.js';
import pkg from '../package.json';

test('the funding link in package.json gets a name', () => {
  expect(providerName(pkg.funding)).toBe('Ko-fi');
});
