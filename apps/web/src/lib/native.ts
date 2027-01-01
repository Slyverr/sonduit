// What the web view cannot do itself. On Android it goes through the bridge MainActivity adds,
// on the desktop through a command of the app.
import * as shell from './shell.ts';
import type { ThemeChoice } from './shell.ts';

interface SonduitBridge {
  microphoneAllowed(): boolean;
  deviceName(): string;
  takePairLink(): string | null;
  showLink(notice: string): void;
  hideLink(): void;
  setQuickConnect(notice: string, linked: boolean): void;
  takeQuickConnect(): string | null;
  watchAudio(on: boolean): void;
  watchHeadset(): void;
  setLightSystemBars(light: boolean): void;
  haptic(): void;
  openUrl(url: string): void;
}

declare global {
  interface Window {
    SonduitBridge?: SonduitBridge;
  }
}

const bridge = () => window.SonduitBridge;

/** Whether Android lets the app record. Without the bridge there is nothing to ask. */
export const microphoneAllowed = () => bridge()?.microphoneAllowed() ?? true;

/** What the phone is called in its own settings. */
export const deviceName = () => bridge()?.deviceName();

/** The pairing link the app was opened with, once. */
export const takePairLink = () => bridge()?.takePairLink();

/**
 * Keeps a link running in the background, behind a notification with mute, disconnect and, when
 * the computer offers them, media buttons. `notice` is what it shows.
 */
export const showLink = (notice: unknown) => bridge()?.showLink(JSON.stringify(notice));
export const hideLink = () => bridge()?.hideLink();

/**
 * While the app is away and there is no link: a notification that offers to connect, and another when
 * the computer asks. `notice` is what they say, null for neither.
 */
export const setQuickConnect = (notice: unknown, linked: boolean) =>
  bridge()?.setQuickConnect(notice ? JSON.stringify(notice) : '', linked);

/** The id of the computer one of those was pressed for, '' for the selected one, once; else null. */
export const takeQuickConnect = () => bridge()?.takeQuickConnect() ?? null;

/** While on, the app raises `sonduit:smartaudio` on the window, and `sonduit:audioevent` for a low battery. */
export const watchAudio = (on: boolean) => bridge()?.watchAudio(on);

/**
 * From now on the app raises `sonduit:headset` with whether anything is attached to play into, whether
 * it is a worn headset, and whether it is over Bluetooth, and `sonduit:audioevent` when headphones go.
 */
export const watchHeadset = () => bridge()?.watchHeadset();

/**
 * Fits what the system draws around the app to its theme: the icons of the phone's bars, or the
 * title bar of the desktop window, which can follow the system by itself.
 */
export function setSystemBars(choice: ThemeChoice, light: boolean) {
  const b = bridge();
  if (b) b.setLightSystemBars(light);
  else shell.setTitleBar(choice);
}

/**
 * A light haptic tick on every control of the phone, and links to other sites opened in the
 * browser: inside the app's web view they would replace the app.
 */
export function initNative() {
  document.addEventListener(
    'pointerdown',
    (event) => {
      const target = event.target instanceof Element ? event.target : null;
      if (target?.closest('button:not(:disabled), [role="switch"], a')) bridge()?.haptic();
    },
    { passive: true }
  );
  document.addEventListener('click', (event) => {
    const target = event.target instanceof Element ? event.target : null;
    const link = target?.closest('a[href]');
    if (!(link instanceof HTMLAnchorElement)) return;
    const url = new URL(link.href, location.href);
    if (url.origin !== location.origin && /^https?:$/.test(url.protocol)) {
      event.preventDefault();
      const b = bridge();
      if (b) b.openUrl(url.href);
      else shell.openUrl(url.href);
    }
  });
}
