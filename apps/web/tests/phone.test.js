import { describe, expect, test } from 'bun:test';
import { loadPrefs, savePrefs } from '../src/lib/phone/prefs.js';
import { connectionState, meter, selectedName } from '../src/lib/phone/view.js';

const storage = (value = null) => {
  let saved = value;
  return { getItem: () => saved, setItem: (_, v) => (saved = v) };
};

describe('prefs', () => {
  test('defaults when nothing or nonsense is saved', () => {
    const defaults = {
      micEnabled: true,
      spkEnabled: true,
      micGain: 1,
      spkGain: 1,
      controlsOpen: false,
      profile: 'auto',
      echoCancel: true,
      exclusive: false,
      smartAudio: true,
      quickConnect: false,
      meters: true,
    };
    for (const saved of [null, 'not json', 'null', '{"micEnabled":"no","micGain":null}']) {
      expect(loadPrefs(storage(saved))).toEqual(defaults);
    }
  });

  test('keeps gains within what the shell accepts', () => {
    const prefs = loadPrefs(storage('{"micGain":9,"spkGain":0}'));
    expect([prefs.micGain, prefs.spkGain]).toEqual([2, 0.1]);
  });

  test('reads back what it saved', () => {
    const store = storage();
    const prefs = {
      micEnabled: false,
      spkEnabled: true,
      micGain: 1.4,
      spkGain: 0.5,
      controlsOpen: true,
      profile: 'stable',
      echoCancel: false,
      exclusive: true,
      smartAudio: false,
      quickConnect: true,
      meters: false,
    };
    savePrefs(store, prefs);
    expect(loadPrefs(store)).toEqual(prefs);
  });
});

describe('connectionState', () => {
  test('connecting until the computer answers', () => {
    expect(connectionState({ running: false, linked: false }, false)).toBe('disconnected');
    expect(connectionState({ running: false, linked: false }, true)).toBe('connecting');
    expect(connectionState({ running: true, linked: false }, false)).toBe('connecting');
    expect(connectionState({ running: true, linked: true }, false)).toBe('connected');
  });
});

test('selectedName tells not yet known from nothing paired', () => {
  const all = [
    { id: 'a', name: 'desk' },
    { id: 'b', name: 'laptop' },
  ];
  expect(selectedName(undefined)).toBeUndefined();
  expect(selectedName({ all: [], selected: null })).toBeNull();
  expect(selectedName({ all, selected: 'b' })).toBe('laptop');
});

describe('meter', () => {
  test('empty unless the channel is live, never past full', () => {
    expect(meter(0.5, false)).toEqual({ scale: 0, pct: 0 });
    expect(meter(0.5, true)).toEqual({ scale: 0.5, pct: 50 });
    expect(meter(3, true)).toEqual({ scale: 1, pct: 100 });
  });
});
