import { describe, expect, test } from 'bun:test';
import {
  CALL_DUCK_GAIN,
  DUCK_GAIN,
  SMART_IDLE,
  type SmartAudio,
  confirmSilence,
  effectiveAudio,
  needsEchoCancel,
  normalizeSmart,
  onHeadphonesGone,
  smartNotices,
  smartReasons,
} from '../src/lib/audio-policy.ts';

const user = { micEnabled: true, spkEnabled: true, micGain: 1.5, spkGain: 1 };
const smart = (changes: Partial<SmartAudio>): SmartAudio => ({ ...SMART_IDLE, ...changes });

describe('effectiveAudio', () => {
  test('each direction yields on its own', () => {
    expect(effectiveAudio(user, SMART_IDLE)).toEqual(user);
    expect(effectiveAudio(user, smart({ spk: 'pause' }))).toEqual({ ...user, spkEnabled: false });
    expect(effectiveAudio(user, smart({ mic: 'pause' }))).toEqual({ ...user, micEnabled: false });
    expect(effectiveAudio(user, smart({ spk: 'duck' }))).toEqual({ ...user, spkGain: DUCK_GAIN });
    expect(effectiveAudio(user, smart({ spk: 'duck', spkWhy: 'call' }))).toEqual({
      ...user,
      spkGain: CALL_DUCK_GAIN,
    });
  });

  test('scales user speaker gain when ducking prompts and calls', () => {
    const louder = { ...user, spkGain: 1.5 };
    expect(effectiveAudio(louder, smart({ spk: 'duck', spkWhy: 'duck' })).spkGain).toBe(1.5 * DUCK_GAIN);
    expect(effectiveAudio(louder, smart({ spk: 'duck', spkWhy: 'call' })).spkGain).toBe(1.5 * CALL_DUCK_GAIN);
    expect(effectiveAudio({ ...user, spkGain: 0.4 }, smart({ spk: 'duck', spkWhy: 'call' })).spkGain).toBe(
      0.4 * CALL_DUCK_GAIN
    );
  });

  test('what the computer blocks is not sent or played', () => {
    expect(effectiveAudio(user, SMART_IDLE, { mic: true })).toEqual({ ...user, micEnabled: false });
    expect(effectiveAudio(user, SMART_IDLE, { speaker: true })).toEqual({ ...user, spkEnabled: false });
  });

  test('never turns on what the user turned off', () => {
    const off = { ...user, micEnabled: false, spkEnabled: false };
    expect(effectiveAudio(off, SMART_IDLE)).toEqual(off);
  });
});

test('the echo canceller stays on outside Ultra-Low, as it reduces noise too', () => {
  const unheard = { speakerBlocked: true, headset: true };
  for (const profile of ['auto', 'stable'] as const) {
    const prefs = { echoCancel: true, profile, spkEnabled: false };
    expect(needsEchoCancel(prefs, unheard)).toBe(true);
    expect(needsEchoCancel({ ...prefs, echoCancel: false }, unheard)).toBe(false);
  }
});

test('Ultra-Low cancels echo only while the microphone can hear the speaker', () => {
  const prefs = { echoCancel: true, profile: 'low' as const, spkEnabled: true };
  const heard = { speakerBlocked: false, headset: false };
  expect(needsEchoCancel(prefs, heard)).toBe(true);
  expect(needsEchoCancel({ ...prefs, spkEnabled: false }, heard)).toBe(false);
  expect(needsEchoCancel(prefs, { ...heard, speakerBlocked: true })).toBe(false);
  expect(needsEchoCancel(prefs, { ...heard, headset: true })).toBe(false);
  expect(needsEchoCancel({ ...prefs, echoCancel: false }, heard)).toBe(false);
});

test('a report from the phone falls back to playing when it makes no sense', () => {
  expect(normalizeSmart(null)).toEqual(SMART_IDLE);
  expect(normalizeSmart({ spk: 'explode', mic: 7 })).toEqual(SMART_IDLE);
  const report: SmartAudio = { spk: 'duck', spkWhy: 'duck', mic: 'pause', micWhy: 'blocked' };
  expect(normalizeSmart(report)).toEqual(report);
});

test("another app's silenced recording is not taken for ours", () => {
  const silenced = smart({ mic: 'pause', micWhy: 'recording' });
  expect(confirmSilence(silenced, true)).toEqual(silenced);
  expect(confirmSilence(silenced, false)).toEqual(SMART_IDLE);
  // A call holds the microphone back whatever the capture hears.
  const call = smart({ mic: 'pause', micWhy: 'call' });
  expect(confirmSilence(call, false)).toEqual(call);
});

test('each channel has its own reason, also in a call', () => {
  const on = { micEnabled: true, spkEnabled: true };
  const call = smart({ spk: 'pause', spkWhy: 'call', mic: 'pause', micWhy: 'call' });
  expect(smartReasons(SMART_IDLE, on)).toEqual({ speaker: '', mic: '' });
  expect(smartReasons(call, on)).toEqual({ speaker: 'smart.spkCall', mic: 'smart.micCall' });
  expect(smartReasons(call, { micEnabled: true, spkEnabled: false })).toEqual({ speaker: '', mic: 'smart.micCall' });
});

test('a call in an app lowers the speaker and says so', () => {
  const on = { micEnabled: true, spkEnabled: true };
  const call = smart({ spk: 'duck', spkWhy: 'call', mic: 'pause', micWhy: 'call' });
  expect(smartReasons(call, on)).toEqual({ speaker: 'smart.spkCallDuck', mic: 'smart.micCall' });
});

describe('smartNotices', () => {
  const on = { micEnabled: true, spkEnabled: true };

  test('explains what is held back', () => {
    expect(smartNotices(SMART_IDLE, on)).toEqual([]);
    const busy = smart({ spk: 'pause', spkWhy: 'media', mic: 'pause', micWhy: 'recording' });
    expect(smartNotices(busy, on)).toEqual(['smart.spkMedia', 'smart.micRecording']);
    expect(smartNotices(smart({ spk: 'duck' }), on)).toEqual(['smart.spkDuck']);
    expect(smartNotices(smart({ mic: 'pause', micWhy: 'blocked' }), on)).toEqual(['smart.micBlocked']);
  });

  test('a call holding both back is one line', () => {
    const call = smart({ spk: 'pause', spkWhy: 'call', mic: 'pause', micWhy: 'call' });
    expect(smartNotices(call, on)).toEqual(['smart.call']);
  });

  test('says nothing about channels the user switched off', () => {
    const busy = smart({ spk: 'pause', spkWhy: 'media', mic: 'pause', micWhy: 'recording' });
    expect(smartNotices(busy, { micEnabled: false, spkEnabled: true })).toEqual(['smart.spkMedia']);
    expect(smartNotices(busy, { micEnabled: false, spkEnabled: false })).toEqual([]);
  });
});

test('headphones that go pause the computer, silence the phone, or change nothing', () => {
  const into = { heard: true, canControl: true };
  expect(onHeadphonesGone('pause', into)).toEqual({ mute: false, pause: true });
  expect(onHeadphonesGone('mute', into)).toEqual({ mute: true, pause: false });
  expect(onHeadphonesGone('keep', into)).toEqual({ mute: false, pause: false });

  // A computer that does not let the phone pause it must still not play out loud.
  expect(onHeadphonesGone('pause', { heard: true, canControl: false })).toEqual({ mute: true, pause: false });
  // Nor is what someone hears at the computer paused, when the phone was not playing it.
  expect(onHeadphonesGone('pause', { heard: false, canControl: true })).toEqual({ mute: false, pause: false });
});
