import { expect, test } from 'bun:test';
import { providerName } from '../src/lib/providers.js';
import pkg from '../package.json';

test('every funding link in package.json gets a name', () => {
  expect(pkg.funding.map(providerName)).toEqual(['GitHub Sponsors', 'Ko-fi']);
});
