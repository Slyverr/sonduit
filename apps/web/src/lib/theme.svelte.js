import { setSystemBars } from './native.js';

const KEY = 'sonduit_theme';
const systemLight = matchMedia('(prefers-color-scheme: light)');

/** What was chosen: 'auto' (the system's theme), 'dark' or 'light'. */
export const theme = $state({ choice: 'auto' });

function apply() {
  const light = theme.choice === 'auto' ? systemLight.matches : theme.choice === 'light';
  document.documentElement.dataset.theme = light ? 'light' : 'dark';
  setSystemBars(theme.choice, light);
}

/** Shows the saved choice and, in Auto, keeps up with the system while the app is open. */
export function initTheme() {
  const saved = localStorage.getItem(KEY);
  if (saved === 'light' || saved === 'dark') theme.choice = saved;
  apply();
  systemLight.addEventListener('change', apply);
}

export function setTheme(choice) {
  theme.choice = choice;
  localStorage.setItem(KEY, choice);
  apply();
}
