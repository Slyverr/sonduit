// What the web view cannot do itself. On Android it goes through the bridge MainActivity adds,
// on the desktop through a command of the app.
import * as shell from './shell.js';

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
export const showLink = (notice) => bridge()?.showLink(JSON.stringify(notice));
export const hideLink = () => bridge()?.hideLink();

/**
 * While the app is away and there is no link: a notification that offers to connect, and another when
 * the computer asks. `notice` is what they say, null for neither.
 */
export const setQuickConnect = (notice, linked) => bridge()?.setQuickConnect(notice ? JSON.stringify(notice) : '', linked);

/** The id of the computer one of those was pressed for, '' for the selected one, once; else null. */
export const takeQuickConnect = () => bridge()?.takeQuickConnect() ?? null;

/** While on, the app raises `sonduit:smartaudio` on the window, and `sonduit:audioevent` for a low battery. */
export const watchAudio = (on) => bridge()?.watchAudio(on);

/**
 * From now on the app raises `sonduit:headset` with whether anything is attached to play into, whether
 * it is a worn headset, and whether it is over Bluetooth, and `sonduit:audioevent` when headphones go.
 */
export const watchHeadset = () => bridge()?.watchHeadset();

/**
 * Fits what the system draws around the app to its theme: the icons of the phone's bars, or the
 * title bar of the desktop window, which can follow the system by itself.
 */
export function setSystemBars(choice, light) {
  if (bridge()) bridge().setLightSystemBars(light);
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
      if (event.target.closest?.('button:not(:disabled), [role="switch"], a')) bridge()?.haptic();
    },
    { passive: true }
  );
  document.addEventListener('click', (event) => {
    const link = event.target.closest?.('a[href]');
    if (!link) return;
    const url = new URL(link.href, location.href);
    if (url.origin !== location.origin && /^https?:$/.test(url.protocol)) {
      event.preventDefault();
      if (bridge()) bridge().openUrl(url.href);
      else shell.openUrl(url.href);
    }
  });
}
