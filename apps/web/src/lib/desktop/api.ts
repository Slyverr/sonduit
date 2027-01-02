// The host's HTTP API (apps/host/src/server/api.rs), for this computer only.
import * as shell from '../shell.ts';
import type { AudioChanges } from '../generated/AudioChanges.ts';
import type { Device } from '../generated/Device.ts';
import type { DeviceChanges } from '../generated/DeviceChanges.ts';
import type { Devices } from '../generated/Devices.ts';
import type { Health } from '../generated/Health.ts';
import type { PairingStarted } from '../generated/PairingStarted.ts';
import type { PairingStatus } from '../generated/PairingStatus.ts';

export type {
  AudioChanges,
  Device as PairedDevice,
  DeviceChanges,
  Health as HostHealth,
  PairingStarted as PairingStart,
  PairingStatus,
};
export type { DeviceStatus } from '../generated/DeviceStatus.ts';
export type { Setup as HostSetup } from '../generated/Setup.ts';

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

export const health = () => request<Health>('/api/health');
export const changeAudio = (changes: AudioChanges) => request<void>('/api/audio', 'PATCH', changes);
export const devices = async () => (await request<Devices>('/api/devices')).devices;
export const changeDevice = (id: string, changes: DeviceChanges) => request<void>(device(id), 'PATCH', changes);
export const connectDevice = (id: string) => request<void>(`${device(id)}/connect`, 'POST');
export const disconnectDevice = (id: string) => request<void>(`${device(id)}/disconnect`, 'POST');
export const forgetDevice = (id: string) => request<void>(device(id), 'DELETE');
export const startPairing = () => request<PairingStarted>('/api/pair/start', 'POST');
export const pairingStatus = () => request<PairingStatus>('/api/pair/status');
export const stopPairing = () => request<void>('/api/pair/stop', 'POST');
