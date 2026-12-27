import { expect, test } from 'bun:test';
import { ICONS, tileOf } from '../src/lib/desktop/pictures.js';

test('a device shows its photo, its icon, or a phone', () => {
  const photo = 'data:image/webp;base64,AA';
  expect(tileOf(photo)).toEqual({ picture: photo });
  for (const { picture, icon } of ICONS) expect(tileOf(picture)).toEqual({ icon });
  expect(tileOf('icon:unknown')).toEqual({ icon: ICONS[0].icon });
  expect(tileOf()).toEqual({ icon: ICONS[0].icon });
});
