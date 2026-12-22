// The Rust commands of the Android app (apps/shell/src/commands.rs).
const call = (command, args) => window.__TAURI__.core.invoke(command, args);

export const paired = () => call('paired');
export const pair = (address, pin, name) => call('pair', { address, pin, name });
export const forget = () => call('forget');
export const connect = () => call('connect');
export const disconnect = () => call('disconnect');
export const setAudio = (microphone, speaker) => call('set_audio', { microphone, speaker });
export const status = () => call('status');
