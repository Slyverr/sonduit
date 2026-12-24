// The Rust commands of the app (apps/shell/src/).
import { invoke } from './tauri.js';

export const platform = () => invoke('platform');
export const computers = () => invoke('computers');
export const pair = (address, pin, name, key) => invoke('pair', { address, pin, name, key });
export const select = (id) => invoke('select', { id });
export const forget = (id) => invoke('forget', { id });
export const connect = () => invoke('connect');
export const disconnect = () => invoke('disconnect');
export const status = () => invoke('status');
export const media = (action) => invoke('media', { action });
export const cover = (art) => invoke('cover', { art });
export const announce = () => invoke('announce');
export const setTuning = (profile, echoCancel, exclusive) => invoke('set_tuning', { profile, echoCancel, exclusive });
export const setAudio = (microphone, speaker, microphoneGain, speakerGain, record) =>
  invoke('set_audio', { microphone, speaker, microphoneGain, speakerGain, record });

// The desktop app's own.
export const hostUrl = () => invoke('host_url');
export const openUrl = (url) => invoke('open_url', { url });
export const alwaysOnTop = () => invoke('always_on_top');
export const startHost = () => invoke('start_host');
export const startAtLogin = () => invoke('start_at_login');
export const setStartAtLogin = (on) => invoke('set_start_at_login', { on });
export const setAlwaysOnTop = (onTop) => invoke('set_always_on_top', { onTop });
