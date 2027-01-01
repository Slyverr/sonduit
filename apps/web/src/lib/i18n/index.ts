import { addMessages, init, locale } from 'svelte-i18n';
import en from './en.json';
import ar from './ar.json';
import fr from './fr.json';
import es from './es.json';
import { pickLocale } from './detect.ts';

export const LOCALES: { code: string; label: string; rtl?: boolean }[] = [
  { code: 'en', label: 'English' },
  { code: 'ar', label: 'العربية', rtl: true },
  { code: 'fr', label: 'Français' },
  { code: 'es', label: 'Español' },
];

const KEY = 'sonduit_lang';

addMessages('en', en);
addMessages('ar', ar);
addMessages('fr', fr);
addMessages('es', es);

export function setupI18n() {
  const codes = LOCALES.map((l) => l.code);
  const saved = localStorage.getItem(KEY);
  // A saved choice wins; otherwise follow the system's language list.
  const initialLocale = saved && codes.includes(saved) ? saved : pickLocale(navigator.languages, codes, 'en');
  init({ fallbackLocale: 'en', initialLocale });
  applyDirection(initialLocale);
}

export function setLanguage(code: string) {
  locale.set(code);
  localStorage.setItem(KEY, code);
  applyDirection(code);
}

function applyDirection(code: string) {
  document.documentElement.dir = LOCALES.find((l) => l.code === code)?.rtl ? 'rtl' : 'ltr';
  document.documentElement.lang = code;
}
