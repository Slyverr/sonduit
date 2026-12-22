// Project links and version, injected from package.json by vite.config.js.
export const APP_VERSION = __APP_VERSION__;
export const REPOSITORY_URL = __REPOSITORY_URL__;
export const FUNDING_URLS = __FUNDING_URLS__;

/** The host running on this computer (`sonduit serve`); the CSP in tauri.conf.json allows it. */
export const HOST_URL = 'http://127.0.0.1:8765';
