import { expect, test } from 'bun:test';
import { ANSWER_MS, createPressed } from '../src/lib/phone/pressed.ts';

import type { MediaState } from '../src/lib/shell.ts';

const media = (playing: boolean, player = 'Player'): MediaState => ({
  canSee: true,
  canControl: true,
  micBlocked: false,
  speakerBlocked: false,
  track: { title: '', artist: '', art: '', player, playing, position: 0, length: 0 },
});

test('a press shows at once and stands until the computer has had time to answer', () => {
  let time = 0;
  const pressed = createPressed(() => time);
  expect(pressed.applyTo(media(true))).toEqual(media(true));

  expect(pressed.press(media(true), 'playpause')).toEqual(media(false));
  expect(pressed.applyTo(media(true))).toEqual(media(false));
  expect(pressed.waiting()).toBe(true);

  // The player refused.
  time = ANSWER_MS;
  expect(pressed.applyTo(media(true))).toEqual(media(true));
  expect(pressed.waiting()).toBe(false);
});

test('pressing twice quickly ends where it began, whatever comes in between', () => {
  const pressed = createPressed(() => 0);
  const paused = pressed.press(media(true), 'playpause');
  expect(pressed.press(paused, 'playpause')).toEqual(media(true));
  expect(pressed.applyTo(media(false))).toEqual(media(true));
});

test('a press counts only for the player it was meant for', () => {
  const pressed = createPressed(() => 0);
  pressed.press(media(true), 'playpause');
  expect(pressed.applyTo(media(true, 'Other'))).toEqual(media(true, 'Other'));
  expect(pressed.applyTo(null)).toBe(null);
  expect(
    pressed.applyTo({ canSee: true, canControl: true, micBlocked: false, speakerBlocked: false, track: null })
  ).toEqual({
    canSee: true,
    canControl: true,
    micBlocked: false,
    speakerBlocked: false,
    track: null,
  });
});

test('skipping leaves playing as reported', () => {
  const pressed = createPressed(() => 0);
  expect(pressed.press(media(true), 'next')).toEqual(media(true));
  expect(pressed.applyTo(media(false))).toEqual(media(false));
  expect(pressed.waiting()).toBe(true);
});

test('pause never shows as playing, whatever was heard last', () => {
  const pressed = createPressed(() => 0);
  expect(pressed.press(media(true), 'pause')).toEqual(media(false));
  expect(pressed.press(media(false), 'pause')).toEqual(media(false));
});
