import { describe, expect, test, mock } from 'bun:test';

mock.module('../src/lib/config.js', () => ({ REPOSITORY_URL: 'https://github.com/Slyverr/sonduit' }));
const { isNewer } = await import('../src/lib/update.js');

describe('isNewer', () => {
  test('compares each part as a number', () => {
    expect(isNewer('v0.2.0', '0.1.1')).toBe(true);
    expect(isNewer('0.10.0', '0.9.9')).toBe(true);
    expect(isNewer('v0.1.1', '0.1.1')).toBe(false);
    expect(isNewer('v0.1.0', '0.2.0')).toBe(false);
    expect(isNewer('v0.1.1', '0.2.0-next')).toBe(false);
    expect(isNewer('v0.3.0', '0.2.0-next')).toBe(true);
  });
});
