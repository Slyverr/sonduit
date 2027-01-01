// The host's HTTP API (apps/host/src/server/api.rs), for this computer only.
import * as shell from '../shell.ts';

export interface HostSetup {
  noCable?: boolean;
  cableIsOutput?: boolean;
}

export interface HostHealth {
  version: string;
  name: string;
  port?: number;
  addresses?: string[];
  setup?: HostSetup;
  [key: string]: unknown;
}

export interface PairedDevice {
  id: string;
  name: string;
  status: string;
  micLevel: number;
  overUsb?: boolean | null;
  allowMic: boolean;
  allowSpeaker: boolean;
  allowMedia: boolean;
  showNowPlaying: boolean;
  micGain: number;
  speakerGain: number;
  picture?: string;
  [key: string]: unknown;
}

export interface PairingStart {
  pin: string;
  addresses: string[];
  publicKey: string;
  expiresIn: number;
}

export interface PairingStatus {
  open: boolean;
  paired?: string | null;
}

// Asked once: it only changes with the app's environment.
let hostUrl: Promise<string> | undefined;

async function request<T = unknown>(path: string, method = 'GET', body?: unknown): Promise<T> {
  hostUrl ??= shell.hostUrl();
  const response = await fetch((await hostUrl) + path, {
    method,
    headers: body ? { 'Content-Type': 'application/json' } : undefined,
    body: body ? JSON.stringify(body) : undefined,
    signal: AbortSignal.timeout(3000),
  });
  if (!response.ok) {
    const failure = (await response.json().catch(() => null)) as { error?: string } | null;
    throw new Error(failure?.error ?? `HTTP ${response.status}`);
  }
  return (response.status === 204 ? null : await response.json()) as T;
}

const device = (id: string) => `/api/devices/${encodeURIComponent(id)}`;

export const health = () => request<HostHealth>('/api/health');
export const devices = async () => (await request<{ devices: PairedDevice[] }>('/api/devices')).devices;
export const changeDevice = (id: string, changes: Record<string, unknown>) =>
  request<void>(device(id), 'PATCH', changes);
export const connectDevice = (id: string) => request<void>(`${device(id)}/connect`, 'POST');
export const disconnectDevice = (id: string) => request<void>(`${device(id)}/disconnect`, 'POST');
export const forgetDevice = (id: string) => request<void>(device(id), 'DELETE');
export const startPairing = () => request<PairingStart>('/api/pair/start', 'POST');
export const pairingStatus = () => request<PairingStatus>('/api/pair/status');
export const stopPairing = () => request<void>('/api/pair/stop', 'POST');
