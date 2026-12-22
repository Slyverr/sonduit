// What only the Android side can do, through the bridge MainActivity adds to the web view.
const bridge = () => window.SonduitBridge;

/** Keeps the status and navigation bar icons readable on the app's own theme. */
export const setLightSystemBars = (light) => bridge()?.setLightSystemBars(light);

/**
 * A light haptic tick on every control, and links to other sites opened in the browser: inside the
 * app's web view they would replace the app.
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
    if (!link || !bridge()) return;
    const url = new URL(link.href, location.href);
    if (url.origin !== location.origin && /^https?:$/.test(url.protocol)) {
      event.preventDefault();
      bridge().openUrl(url.href);
    }
  });
}
