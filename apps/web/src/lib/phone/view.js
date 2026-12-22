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

/** Whether there is anything to show of the computer's players. */
export function showsMedia(state, media) {
  return state === 'connected' && Boolean(media && (media.canSee || media.canControl));
}

/** A 0..1 level as the meter's bar and percentage; empty when the channel is not carrying audio. */
export function meter(level, live) {
  const scale = live ? Math.max(0, Math.min(1, level)) : 0;
  return { scale, pct: Math.round(scale * 100) };
}
