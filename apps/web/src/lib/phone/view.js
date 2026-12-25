// What the screens show, derived from the shell's status().

/** 'connecting' until the computer answers. */
export function connectionState(status, opening) {
  if (opening || (status.running && !status.linked)) return 'connecting';
  return status.running ? 'connected' : 'disconnected';
}

/** The selected computer's name; null when none is paired, undefined until the list is known. */
export function selectedName(computers) {
  if (!computers) return undefined;
  return computers.all.find((computer) => computer.id === computers.selected)?.name ?? null;
}

/** The few words a channel's row has room for, by the message that says it in full. */
const IN_ROW = {
  'live.micPermissionHint': 'live.micPermissionRow',
  'smart.spkMedia': 'smart.spkMediaRow',
  'smart.spkDuck': 'smart.spkDuckRow',
  'smart.spkCall': 'smart.callRow',
  'smart.spkCallDuck': 'smart.callDuckRow',
  'smart.micCall': 'smart.callRow',
  'smart.micRecording': 'smart.micRecordingRow',
  'smart.micBlocked': 'smart.micBlockedRow',
  'smart.noisy': 'smart.noisyRow',
};
export const rowReason = (reason) => IN_ROW[reason];

/** Whether there is anything to show of the computer's players. */
export function showsMedia(state, media) {
  return state === 'connected' && Boolean(media && (media.canSee || media.canControl));
}

/** A 0..1 level as the meter's bar and percentage; empty when the channel is not carrying audio. */
export function meter(level, live) {
  const scale = live ? Math.max(0, Math.min(1, level)) : 0;
  return { scale, pct: Math.round(scale * 100) };
}

/**
 * The message keys of a running link's notification: what its header and state line say, and its mute
 * buttons. A channel the computer has blocked has no button, as its switch in Live is disabled.
 */
export function linkNotice({ state, overUsb, prefs, micBlocked, speakerBlocked }) {
  const connected = state === 'connected';
  const micOff = !prefs.micEnabled || micBlocked;
  const speakerOff = !prefs.spkEnabled || speakerBlocked;
  // A blocked channel shows as muted and cannot be pressed.
  // Spoken: what a press does, or why there is none.
  const button = (label, off, blocked, [mute, unmute, muted]) => ({
    label: off ? 'background.muted' : label,
    description: blocked ? muted : off ? unmute : mute,
    on: !off,
    enabled: !blocked,
  });
  return {
    // The buttons show what is muted, so a line of text is only for what they cannot.
    text: connected ? null : 'common.connecting',
    via: connected && overUsb != null ? (overUsb ? 'common.usb' : 'common.wifi') : null,
    mic: button('background.mic', micOff, micBlocked, [
      'background.muteMic',
      'background.unmuteMic',
      'background.micMuted',
    ]),
    speaker: button('background.speaker', speakerOff, speakerBlocked, [
      'background.muteSpeaker',
      'background.unmuteSpeaker',
      'background.speakerMuted',
    ]),
  };
}

/**
 * The notification's now-playing card, or null without one. Words the app supplies come as
 * message keys in `titleKey` and `subtitleKey`. A computer that hides what plays still gets the
 * controls it allows.
 */
export function playerNotice(state, media) {
  if (!showsMedia(state, media)) return null;
  const track = media.canSee ? media.track : null;
  if (!track && (media.canSee || !media.canControl)) return null;
  const card = {
    song: track?.title || '',
    title: track?.title || track?.player || '',
    subtitle: track?.artist || track?.player || '',
    playing: Boolean(track?.playing),
    canControl: Boolean(media.canControl),
  };
  if (!card.title) card.titleKey = track ? 'dock.title' : 'dock.controls';
  if (!card.canControl) card.subtitleKey = 'dock.off';
  return card;
}
