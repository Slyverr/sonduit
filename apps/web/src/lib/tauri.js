/** Calls a command of the Tauri shell (`withGlobalTauri` is on). */
export const invoke = (command, args) => window.__TAURI__.core.invoke(command, args);
