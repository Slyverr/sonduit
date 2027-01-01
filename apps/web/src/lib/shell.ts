// The Rust commands of the app (apps/shell/src/).
import { invoke } from './tauri.ts';
import type { MediaAction } from './generated/MediaAction.ts';
import type { MediaState } from './generated/MediaState.ts';
import type { NowPlaying } from './generated/NowPlaying.ts';

export type { MediaAction, MediaState, NowPlaying as Track };
export type AudioProfile = 'auto' | 'low' | 'stable';
export type ThemeChoice = 'auto' | 'dark' | 'light';

// Android-only shell DTOs (apps/shell/src/phone/ is gated behind cfg(target_os = "android"),
// so ts-rs export tests cannot execute on Linux).
export interface Computer {
  id: string;
  name: string;
}

export interface Computers {
  all: Computer[];
  selected: string | null;
}

export interface DelayLeg {
  name: string;
  ms: number;
}

export interface LinkStats {
  lossPct: number;
  rttMs: number;
  jitterMs: number;
  underruns: number;
  bufferMs: number;
  targetMs: number;
  speakerMs: number;
  micMs: number;
  speakerLegs: DelayLeg[];
  micLegs: DelayLeg[];
}

export interface PictureRef {
  host: string;
  art: string;
}

export interface LinkStatus {
  running: boolean;
  linked: boolean;
  dismissed: boolean;
  devicesRefused: boolean;
  roundTripMs: number;
  overUsb: boolean | null;
  microphoneLevel: number;
  microphoneSilent: boolean;
  speakerLevel: number;
  media: MediaState | null;
  picture: PictureRef | null;
  link: LinkStats | null;
}

export const platform = () => invoke<string>('platform');
export const computers = () => invoke<Computers>('computers');
export const pair = (address: string, pin: string, name: string, key: string) =>
  invoke<void>('pair', { address, pin, name, key });
export const select = (id: string) => invoke<void>('select', { id });
export const forget = (id: string) => invoke<void>('forget', { id });
export const connect = () => invoke<void>('connect');
export const disconnect = () => invoke<void>('disconnect');
export const status = () => invoke<LinkStatus>('status');
export const media = (action: MediaAction) => invoke<void>('media', { action });
export const cover = (art: string) => invoke<ArrayBuffer | Uint8Array | number[] | null>('cover', { art });
export const announce = () => invoke<string | null>('announce');
export const setProfile = (profile: AudioProfile) => invoke<void>('set_profile', { profile });
export const setAudio = (
  microphone: boolean,
  speaker: boolean,
  microphoneGain: number,
  speakerGain: number,
  record: boolean,
  echoCancel: boolean
) => invoke<void>('set_audio', { microphone, speaker, microphoneGain, speakerGain, record, echoCancel });

// The desktop app's own.
export const hostUrl = () => invoke<string>('host_url');
export const openUrl = (url: string) => invoke<void>('open_url', { url });
export const setTitleBar = (theme: ThemeChoice) => invoke<void>('set_title_bar', { theme });
export const alwaysOnTop = () => invoke<boolean | null>('always_on_top');
export const startHost = () => invoke<void>('start_host');
export const startAtLogin = () => invoke<boolean | null>('start_at_login');
export const setStartAtLogin = (on: boolean) => invoke<void>('set_start_at_login', { on });
export const setAlwaysOnTop = (onTop: boolean) => invoke<void>('set_always_on_top', { onTop });
