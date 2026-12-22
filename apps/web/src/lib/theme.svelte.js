import { setLightSystemBars } from './native.js';

const KEY = 'sonduit_theme';

export const theme = $state({ current: 'dark' });

function apply(name) {
  theme.current = name;
  document.documentElement.dataset.theme = name;
  setLightSystemBars(name === 'light');
}

/** The saved choice, else the system's. */
export function initTheme() {
  const saved = localStorage.getItem(KEY);
  const system = matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark';
  apply(saved === 'light' || saved === 'dark' ? saved : system);
}

export function setTheme(name) {
  localStorage.setItem(KEY, name);
  apply(name);
}
