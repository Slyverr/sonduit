import type { LinkStats } from './shell.ts';

/** How good the link is, as a design-system tone. */
export function linkTone(link: Pick<LinkStats, 'lossPct' | 'rttMs' | 'jitterMs'> | null | undefined) {
  if (!link) return 'muted';
  if (link.lossPct >= 5 || link.rttMs >= 80) return 'danger';
  if (link.lossPct >= 1 || link.rttMs >= 30 || link.jitterMs >= 15) return 'warning';
  return 'success';
}
