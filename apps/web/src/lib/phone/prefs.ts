// What the phone remembers between starts.
import type { HeadphonesGoneChoice } from '../audio-policy.ts';
import type { AudioProfile } from '../shell.ts';

const KEY = 'sonduit_prefs';

export const GAIN_MIN = 0.1;
export const GAIN_MAX = 2;

export interface PhonePrefs {
  micEnabled: boolean;
  spkEnabled: boolean;
  micGain: number;
  spkGain: number;
  controlsOpen: boolean;
  /** 'auto', 'low' or 'stable'. */
  profile: AudioProfile;
  echoCancel: boolean;
  /** Make way for calls and other apps' audio. */
  smartAudio: boolean;
  /** When headphones are taken away: 'pause' what plays, 'mute' the speaker, or 'keep' playing. */
  headphonesGone: HeadphonesGoneChoice;
  /** Offer to connect from a notification. */
  quickConnect: boolean;
  /** Moving level bars on Live. They cost processor time and battery. */
  meters: boolean;
}

const DEFAULTS: PhonePrefs = {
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

/** Reads the saved choices; anything missing or of the wrong kind keeps its default. */
export function loadPrefs(storage: Pick<Storage, 'getItem'>): PhonePrefs {
  let saved: Record<string, unknown> = {};
  try {
    const raw = storage.getItem(KEY);
    const parsed: unknown = raw ? JSON.parse(raw) : null;
    saved = parsed && typeof parsed === 'object' ? (parsed as Record<string, unknown>) : {};
  } catch {
    // Damaged storage: start from the defaults.
  }
  const prefs = { ...DEFAULTS } as Record<string, unknown>;
  for (const [name, fallback] of Object.entries(DEFAULTS)) {
    const value = saved[name];
    if (typeof value !== typeof fallback) continue;
    prefs[name] = typeof value === 'number' ? Math.min(GAIN_MAX, Math.max(GAIN_MIN, value)) : value;
  }
  return prefs as unknown as PhonePrefs;
}

export function savePrefs(storage: Pick<Storage, 'setItem'>, prefs: PhonePrefs) {
  storage.setItem(KEY, JSON.stringify(prefs));
}
