// The host's HTTP API (apps/host/src/server/api.rs), for this computer only.
import * as shell from '../shell.js';

// Asked once: it only changes with the app's environment.
let hostUrl;

async function request(path, method = 'GET', body) {
  hostUrl ??= shell.hostUrl();
  const response = await fetch((await hostUrl) + path, {
    method,
    headers: body && { 'Content-Type': 'application/json' },
    body: body && JSON.stringify(body),
    signal: AbortSignal.timeout(3000),
  });
  if (!response.ok) {
    const failure = await response.json().catch(() => null);
    throw new Error(failure?.error ?? `HTTP ${response.status}`);
  }
  return response.status === 204 ? null : response.json();
}

const device = (id) => `/api/devices/${encodeURIComponent(id)}`;

export const health = () => request('/api/health');
export const devices = async () => (await request('/api/devices')).devices;
export const changeDevice = (id, changes) => request(device(id), 'PATCH', changes);
export const connectDevice = (id) => request(`${device(id)}/connect`, 'POST');
export const disconnectDevice = (id) => request(`${device(id)}/disconnect`, 'POST');
export const forgetDevice = (id) => request(device(id), 'DELETE');
export const startPairing = () => request('/api/pair/start', 'POST');
export const pairingStatus = () => request('/api/pair/status');
export const stopPairing = () => request('/api/pair/stop', 'POST');
