declare global {
  interface Window {
    __TAURI__: {
      core: {
        invoke<T = unknown>(command: string, args?: Record<string, unknown>): Promise<T>;
      };
    };
  }
}

/** Calls a command of the Tauri shell (`withGlobalTauri` is on). */
export const invoke = <T = unknown>(command: string, args?: Record<string, unknown>): Promise<T> =>
  window.__TAURI__.core.invoke<T>(command, args);
