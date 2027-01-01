import { describe, expect, test } from 'bun:test';
import { loadPrefs, savePrefs } from '../src/lib/phone/prefs.ts';
import type { PhonePrefs } from '../src/lib/phone/prefs.ts';
import type { MediaState } from '../src/lib/shell.ts';
import {
  connectionState,
  linkNotice,
  meter,
  playerNotice,
  selectedName,
  type ConnectionState,
} from '../src/lib/phone/view.ts';

const storage = (value: string | null = null) => {
  let saved = value;
  return { getItem: () => saved, setItem: (_: string, v: string) => (saved = v) };
};

describe('prefs', () => {
  test('defaults when nothing or nonsense is saved', () => {
    const defaults: PhonePrefs = {
      micEnabled: true,
      spkEnabled: true,
      micGain: 1,
      spkGain: 1,
      controlsOpen: false,
      profile: 'auto',
      echoCancel: true,
      smartAudio: true,
      headphonesGone: 'pause',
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
    const prefs: PhonePrefs = {
      micEnabled: false,
      spkEnabled: true,
      micGain: 1.4,
      spkGain: 0.5,
      controlsOpen: true,
      profile: 'stable',
      echoCancel: false,
      smartAudio: false,
      headphonesGone: 'keep',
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

describe('linkNotice', () => {
  const link = {
    state: 'connected' as ConnectionState,
    overUsb: false,
    prefs: { micEnabled: true, spkEnabled: true },
    micBlocked: false,
    speakerBlocked: false,
  };

  const on = (_name: string, label: string, action: string) => ({
    label,
    description: action,
    on: true,
    enabled: true,
  });

  test('says how the link goes and offers to mute', () => {
    expect(linkNotice(link)).toEqual({
      text: null,
      via: 'common.wifi',
      mic: on('mic', 'background.mic', 'background.muteMic'),
      speaker: on('speaker', 'background.speaker', 'background.muteSpeaker'),
    });
  });

  test('names what is muted and offers to unmute it', () => {
    const muted = { ...link, overUsb: true, prefs: { micEnabled: false, spkEnabled: false } };
    const notice = linkNotice(muted);
    expect(notice).toMatchObject({ text: null, via: 'common.usb' });
    expect(notice.mic).toEqual({
      label: 'background.muted',
      description: 'background.unmuteMic',
      on: false,
      enabled: true,
    });
    expect(notice.speaker.description).toBe('background.unmuteSpeaker');
  });

  test('cannot press what the computer has blocked', () => {
    const blocked = linkNotice({ ...link, micBlocked: true });
    expect(blocked.mic).toMatchObject({ on: false, enabled: false, description: 'background.micMuted' });
    expect(linkNotice({ ...link, speakerBlocked: true }).speaker.enabled).toBe(false);
  });

  test('does not say the way before the computer answers', () => {
    expect(linkNotice({ ...link, state: 'connecting' })).toMatchObject({ text: 'common.connecting', via: null });
  });
});

describe('playerNotice', () => {
  const track = { playing: true, title: 'Song', artist: 'Artist', player: 'Player', art: '', position: 0, length: 0 };
  const media: MediaState = { canSee: true, canControl: true, micBlocked: false, speakerBlocked: false, track };

  test('shows what plays', () => {
    expect(playerNotice('connected', media)).toEqual({
      song: 'Song',
      title: 'Song',
      subtitle: 'Artist',
      playing: true,
      canControl: true,
    });
  });

  test('says nothing of a track the computer hides', () => {
    const card = playerNotice('connected', { ...media, canSee: false });
    expect(card).toMatchObject({ song: '', title: '', subtitle: '', titleKey: 'dock.controls' });
  });

  test('says the controls are off', () => {
    expect(playerNotice('connected', { ...media, canControl: false })?.subtitleKey).toBe('dock.off');
  });

  test('has no card with nothing to show', () => {
    expect(playerNotice('connected', { ...media, track: null })).toBeNull();
    expect(playerNotice('connected', { ...media, canSee: false, canControl: false })).toBeNull();
    expect(playerNotice('connecting', media)).toBeNull();
  });
});
