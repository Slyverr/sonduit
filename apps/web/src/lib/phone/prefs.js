// What the phone remembers between starts.
const KEY = 'sonduit_prefs';

export const GAIN_MIN = 0.1;
export const GAIN_MAX = 2;

const DEFAULTS = {
  micEnabled: true,
  spkEnabled: true,
  micGain: 1,
  spkGain: 1,
  controlsOpen: false,
  /** 'auto', 'low' or 'stable'. */
  profile: 'auto',
  echoCancel: true,
  /** Make way for calls and other apps' audio. */
  smartAudio: true,
  /** When headphones are taken away: 'pause' what plays, 'mute' the speaker, or 'keep' playing. */
  headphonesGone: 'pause',
  /** Offer to connect from a notification. */
  quickConnect: false,
  /** Moving level bars on Live. They cost processor time and battery. */
  meters: true,
};

/** Reads the saved choices; anything missing or of the wrong kind keeps its default. */
export function loadPrefs(storage) {
  let saved = {};
  try {
    saved = JSON.parse(storage.getItem(KEY)) ?? {};
  } catch {
    // Damaged storage: start from the defaults.
  }
  const prefs = { ...DEFAULTS };
  for (const [name, fallback] of Object.entries(DEFAULTS)) {
    const value = saved[name];
    if (typeof value !== typeof fallback) continue;
    prefs[name] = typeof value === 'number' ? Math.min(GAIN_MAX, Math.max(GAIN_MIN, value)) : value;
  }
  return prefs;
}

export function savePrefs(storage, prefs) {
  storage.setItem(KEY, JSON.stringify(prefs));
}
