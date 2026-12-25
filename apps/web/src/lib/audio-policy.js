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

/** The messages explaining why a channel the user turned on is paused or lowered. */
export function smartNotices(smart, { micEnabled, spkEnabled }) {
  const speaker = spkEnabled && smart.spk !== 'play' ? smart.spk : '';
  const microphone = micEnabled && smart.mic === 'pause';
  if (speaker === 'pause' && microphone && smart.spkWhy === 'call' && smart.micWhy === 'call') {
    return ['smart.call'];
  }
  const notices = [];
  if (speaker === 'pause') notices.push(smart.spkWhy === 'call' ? 'smart.spkCall' : 'smart.spkMedia');
  if (speaker === 'duck') notices.push('smart.spkDuck');
  if (microphone) {
    const why = { call: 'smart.micCall', blocked: 'smart.micBlocked' };
    notices.push(why[smart.micWhy] ?? 'smart.micRecording');
  }
  return notices;
}
