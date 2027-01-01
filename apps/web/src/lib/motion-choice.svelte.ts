// How much things move: the system's choice, or the user's own over it.
const KEY = 'sonduit_motion';
const systemReduced = typeof matchMedia !== 'undefined' ? matchMedia('(prefers-reduced-motion: reduce)') : null;
let listening = false;

export type MotionChoice = 'auto' | 'full' | 'reduced';

/** What was chosen: 'auto' (as the system says), 'full' or 'reduced'. */
export const motion = $state<{ choice: MotionChoice }>({ choice: 'auto' });

/** Told to the page, where `dur()` and the styles look. */
function apply() {
  const reduced = motion.choice === 'auto' ? Boolean(systemReduced?.matches) : motion.choice === 'reduced';
  document.documentElement.dataset.motion = reduced ? 'reduced' : 'full';
}

/** Takes up the saved choice and, in Auto, keeps up with the system while the app is open. */
export function initMotion() {
  const saved = localStorage.getItem(KEY);
  if (saved === 'full' || saved === 'reduced') motion.choice = saved;
  apply();
  if (systemReduced && !listening) {
    systemReduced.addEventListener('change', apply);
    listening = true;
  }
}

export function setMotion(choice: MotionChoice) {
  motion.choice = choice;
  localStorage.setItem(KEY, choice);
  apply();
}
