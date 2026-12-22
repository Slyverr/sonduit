import { clsx } from 'clsx';
import { twMerge } from 'tailwind-merge';

export function cn(...inputs) {
  return twMerge(clsx(inputs));
}

/** Connection state ('connected' | 'connecting' | 'online' | 'disconnected' | 'offline') → design-system tone. */
export function statusTone(status) {
  return status === 'connected' ? 'success' : status === 'connecting' || status === 'online' ? 'primary' : 'muted';
}

/** Connection state → i18n key. */
export function statusKey(status) {
  return `common.${status}`;
}
