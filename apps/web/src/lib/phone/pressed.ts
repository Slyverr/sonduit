// Pressing play or pause shows at once: the computer's player takes a moment to answer, and until
// then the phone would keep hearing the old state.
import type { MediaAction, MediaState } from '../shell.ts';

/** How long a press counts over what the computer reports; a player that refused shows after it. */
export const ANSWER_MS = 2000;

export function createPressed(now = Date.now) {
  let until = 0;
  let player: string | undefined;
  let playing: boolean | undefined;
  const waiting = () => now() < until;
  return {
    /** The media state to show from now on, given the one shown and what was pressed. */
    press(media: MediaState | null, action: MediaAction) {
      until = now() + ANSWER_MS;
      if (action === 'playpause' || action === 'pause') {
        player = media?.track?.player;
        playing = action === 'playpause' && !media?.track?.playing;
      } else {
        player = undefined;
      }
      return this.applyTo(media);
    },
    /** What the computer reports, with the press laid over it while its answer may be on the way. */
    applyTo(media: MediaState | null): MediaState | null {
      if (!waiting() || !player || !media?.track || media.track.player !== player) return media;
      return { ...media, track: { ...media.track, playing: Boolean(playing) } };
    },
    /** A press may still be changing what the computer reports. */
    waiting,
  };
}
