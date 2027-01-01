import { clsx, type ClassValue } from 'clsx';
import { twMerge } from 'tailwind-merge';

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export type ConnectionToneStatus = 'connected' | 'connecting' | 'online' | 'disconnected' | 'offline';

/** Connection state ('connected' | 'connecting' | 'online' | 'disconnected' | 'offline') → design-system tone. */
export function statusTone(status: string) {
  return status === 'connected' ? 'success' : status === 'connecting' || status === 'online' ? 'primary' : 'muted';
}

/** Connection state → i18n key. */
export function statusKey(status: string) {
  return `common.${status}`;
}
