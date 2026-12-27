// Smart audio: how what else the phone is doing changes what Sonduit sends and plays. SmartAudio.kt
// reports the facts; everything done with them is here, where it can be tested without a phone.

/** How much of its volume the speaker keeps while another app speaks over it. */
export const DUCK_GAIN = 0.25;

export const SMART_IDLE = Object.freeze({ spk: 'play', spkWhy: '', mic: 'play', micWhy: '' });

/** What the phone reported, with anything unknown read as "play". */
export function normalizeSmart(raw) {
  const report = raw && typeof raw === 'object' ? raw : {};
  return {
    spk: ['play', 'duck', 'pause'].includes(report.spk) ? report.spk : 'play',
    spkWhy: typeof report.spkWhy === 'string' ? report.spkWhy : '',
    mic: ['play', 'pause'].includes(report.mic) ? report.mic : 'play',
    micWhy: typeof report.micWhy === 'string' ? report.micWhy : '',
  };
}

/**
 * Android does not say whose a silenced recording is. It gives a silenced one nothing but zeros, so
 * the phone's word about silence counts only while our own capture is silent.
 */
export function confirmSilence(smart, silent) {
  if (silent || !['recording', 'blocked'].includes(smart.micWhy)) return smart;
  return { ...smart, mic: 'play', micWhy: '' };
}

/**
 * What the audio engine should do. `blocked` is what the computer has switched off for this phone.
 * The user's own switches and volumes are never overwritten.
 */
export function effectiveAudio({ micEnabled, spkEnabled, micGain, spkGain }, smart, blocked = {}) {
  return {
    micEnabled: micEnabled && !blocked.mic && smart.mic === 'play',
    spkEnabled: spkEnabled && !blocked.speaker && smart.spk !== 'pause',
    micGain,
    spkGain: smart.spk === 'duck' ? spkGain * DUCK_GAIN : spkGain,
  };
}

/**
 * Whether the microphone goes through the phone's echo canceller. It also reduces noise but costs
 * delay, so Ultra-Low does without it while the microphone cannot hear the computer's sound. A pause
 * by smart audio is too short to reopen the microphone for.
 */
export function needsEchoCancel({ echoCancel, profile, spkEnabled }, { speakerBlocked, headset }) {
  const heard = spkEnabled && !speakerBlocked && !headset;
  return echoCancel && (heard || profile !== 'low');
}

/** Why each channel the user turned on is paused or lowered, as a message key; '' when it is not. */
export function smartReasons(smart, { micEnabled, spkEnabled }) {
  const speaker =
    smart.spkWhy === 'call'
      ? { pause: 'smart.spkCall', duck: 'smart.spkCallDuck' }
      : { pause: 'smart.spkMedia', duck: 'smart.spkDuck' };
  const microphone = { call: 'smart.micCall', blocked: 'smart.micBlocked' };
  return {
    speaker: (spkEnabled && speaker[smart.spk]) || '',
    mic: micEnabled && smart.mic === 'pause' ? (microphone[smart.micWhy] ?? 'smart.micRecording') : '',
  };
}

/** The same in one list, where a call that pauses both is said once. */
export function smartNotices(smart, switches) {
  const { speaker, mic } = smartReasons(smart, switches);
  if (speaker === 'smart.spkCall' && mic === 'smart.micCall') return ['smart.call'];
  return [speaker, mic].filter(Boolean);
}

/**
 * What to do once headphones are gone, for the choice in the settings. `heard`: the computer's sound
 * was playing into them. `canControl`: it has a player that the phone can pause; without one, the
 * speaker is muted instead, so that nothing plays out loud.
 */
export function onHeadphonesGone(choice, { heard, canControl }) {
  if (!heard || choice === 'keep') return { mute: false, pause: false };
  const pause = choice === 'pause' && Boolean(canControl);
  return { mute: !pause, pause };
}
