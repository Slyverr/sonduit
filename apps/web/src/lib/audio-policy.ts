// Smart audio: how what else the phone is doing changes what Sonduit sends and plays. SmartAudio.kt
// reports the facts; everything done with them is here, where it can be tested without a phone.
import type { AudioProfile } from './shell.ts';

export type SmartSpeakerState = 'play' | 'duck' | 'pause';
export type SmartMicState = 'play' | 'pause';
export type HeadphonesGoneChoice = 'pause' | 'mute' | 'keep';

export interface SmartAudio {
  spk: SmartSpeakerState;
  spkWhy: string;
  mic: SmartMicState;
  micWhy: string;
}

export interface AudioSwitches {
  micEnabled: boolean;
  spkEnabled: boolean;
}

export interface AudioSettings extends AudioSwitches {
  micGain: number;
  spkGain: number;
}

export interface BlockedChannels {
  mic?: boolean;
  speaker?: boolean;
}

/** How much of its volume the speaker keeps while another app speaks over it (short prompts). */
export const DUCK_GAIN = 0.25;
/**
 * How much of its volume the speaker keeps during an in-app call. Calls last longer than prompts
 * and Android does not tell when the other party is muted, so -9 dB keeps desktop audio quiet
 * enough under voice without dropping to -12 dB (or deeper if the system ducks too).
 */
export const CALL_DUCK_GAIN = 0.35;

export const SMART_IDLE: Readonly<SmartAudio> = Object.freeze({ spk: 'play', spkWhy: '', mic: 'play', micWhy: '' });

/** What the phone reported, with anything unknown read as "play". */
export function normalizeSmart(raw: unknown): SmartAudio {
  const report = raw && typeof raw === 'object' ? (raw as Record<string, unknown>) : {};
  const spk = report.spk;
  const mic = report.mic;
  return {
    spk: spk === 'play' || spk === 'duck' || spk === 'pause' ? spk : 'play',
    spkWhy: typeof report.spkWhy === 'string' ? report.spkWhy : '',
    mic: mic === 'play' || mic === 'pause' ? mic : 'play',
    micWhy: typeof report.micWhy === 'string' ? report.micWhy : '',
  };
}

/**
 * Android does not say whose a silenced recording is. It gives a silenced one nothing but zeros, so
 * the phone's word about silence counts only while our own capture is silent.
 */
export function confirmSilence(smart: SmartAudio, silent: boolean): SmartAudio {
  if (silent || !['recording', 'blocked'].includes(smart.micWhy)) return smart;
  return { ...smart, mic: 'play', micWhy: '' };
}

/**
 * What the audio engine should do. `blocked` is what the computer has switched off for this phone.
 * The user's own switches and volumes are never overwritten.
 */
export function effectiveAudio(
  { micEnabled, spkEnabled, micGain, spkGain }: AudioSettings,
  smart: SmartAudio,
  blocked: BlockedChannels = {}
): AudioSettings {
  const duckGain = smart.spkWhy === 'call' ? CALL_DUCK_GAIN : DUCK_GAIN;
  return {
    micEnabled: micEnabled && !blocked.mic && smart.mic === 'play',
    spkEnabled: spkEnabled && !blocked.speaker && smart.spk !== 'pause',
    micGain,
    spkGain: smart.spk === 'duck' ? spkGain * duckGain : spkGain,
  };
}

/**
 * Whether the microphone goes through the phone's echo canceller. It also reduces noise but costs
 * delay, so Ultra-Low does without it while the microphone cannot hear the computer's sound. A pause
 * by smart audio is too short to reopen the microphone for.
 */
export function needsEchoCancel(
  { echoCancel, profile, spkEnabled }: { echoCancel: boolean; profile: AudioProfile; spkEnabled: boolean },
  { speakerBlocked, headset }: { speakerBlocked: boolean; headset: boolean }
): boolean {
  const heard = spkEnabled && !speakerBlocked && !headset;
  return echoCancel && (heard || profile !== 'low');
}

/** Why each channel the user turned on is paused or lowered, as a message key; '' when it is not. */
export function smartReasons(smart: SmartAudio, { micEnabled, spkEnabled }: AudioSwitches) {
  const speaker: Partial<Record<SmartSpeakerState, string>> =
    smart.spkWhy === 'call'
      ? { pause: 'smart.spkCall', duck: 'smart.spkCallDuck' }
      : { pause: 'smart.spkMedia', duck: 'smart.spkDuck' };
  const microphone: Record<string, string> = { call: 'smart.micCall', blocked: 'smart.micBlocked' };
  return {
    speaker: (spkEnabled && speaker[smart.spk]) || '',
    mic: micEnabled && smart.mic === 'pause' ? (microphone[smart.micWhy] ?? 'smart.micRecording') : '',
  };
}

/** The same in one list, where a call that pauses both is said once. */
export function smartNotices(smart: SmartAudio, switches: AudioSwitches) {
  const { speaker, mic } = smartReasons(smart, switches);
  if (speaker === 'smart.spkCall' && mic === 'smart.micCall') return ['smart.call'];
  return [speaker, mic].filter(Boolean);
}

/**
 * What to do once headphones are gone, for the choice in the settings. `heard`: the computer's sound
 * was playing into them. `canControl`: it has a player that the phone can pause; without one, the
 * speaker is muted instead, so that nothing plays out loud.
 */
export function onHeadphonesGone(
  choice: HeadphonesGoneChoice,
  { heard, canControl }: { heard: boolean; canControl?: boolean }
) {
  if (!heard || choice === 'keep') return { mute: false, pause: false };
  const pause = choice === 'pause' && Boolean(canControl);
  return { mute: !pause, pause };
}
