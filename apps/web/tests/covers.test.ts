import { expect, test } from 'bun:test';
import { coverCache } from '../src/lib/phone/covers.ts';

import type { MediaState } from '../src/lib/shell.ts';

const playing = (art: string): MediaState => ({
  canSee: true,
  canControl: true,
  micBlocked: false,
  speakerBlocked: false,
  track: { title: 'Song', artist: '', player: '', playing: true, art, position: 0, length: 0 },
});
const settled = () => new Promise((resolve) => setTimeout(resolve));

test('a reference is fetched once and then shown; a new one releases the old', async () => {
  const asked: string[] = [];
  const released: string[] = [];
  const resolve = coverCache(
    async (art) => (asked.push(art), new ArrayBuffer(art.endsWith('gone') ? 0 : 4)),
    () => `blob:${asked.length}`,
    (url) => released.push(url)
  );

  expect(resolve(playing('cover:a'))?.track?.art).toBe('');
  await settled();
  expect(resolve(playing('cover:a'))?.track?.art).toBe('blob:1');
  expect(resolve(playing('cover:gone'))?.track?.art).toBe('');
  await settled();
  expect(resolve(playing('cover:gone'))?.track?.art).toBe('');
  expect(asked).toEqual(['cover:a', 'cover:gone']);
  expect(released).toEqual(['blob:1']);
});

test('web addresses and missing tracks pass through', () => {
  const resolve = coverCache(async () => new ArrayBuffer(0));
  const web = playing('https://img.example/1');
  expect(resolve(web)).toBe(web);
  expect(resolve(null)).toBeNull();
});
