// The Rust commands of the app (apps/shell/src/commands.rs).
import { invoke } from './tauri.js';

export const platform = () => invoke('platform');
export const paired = () => invoke('paired');
export const pair = (address, pin, name) => invoke('pair', { address, pin, name });
export const forget = () => invoke('forget');
export const connect = () => invoke('connect');
export const disconnect = () => invoke('disconnect');
export const status = () => invoke('status');
export const setAudio = (microphone, speaker, microphoneGain, speakerGain) =>
  invoke('set_audio', { microphone, speaker, microphoneGain, speakerGain });
