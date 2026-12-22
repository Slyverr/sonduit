// Picks the UI language: the first preferred language we support, matching the exact tag
// (pt-BR → pt-BR), then its base language (fr-CA → fr), then the closest sibling we ship
// (a "pt-PT" speaker gets "pt-BR"). Falls back when nothing matches.

const base = (tag) => String(tag ?? '').toLowerCase().split(/[-_]/)[0];

/**
 * @param {readonly string[] | string | null | undefined} preferred  e.g. navigator.languages
 * @param {readonly string[]} supported  codes we ship, e.g. ['en','fr']
 * @param {string} fallback
 */
export function pickLocale(preferred, supported, fallback = 'en') {
  const list = (Array.isArray(preferred) ? preferred : [preferred]).filter(Boolean);
  const lower = new Map(supported.map((c) => [c.toLowerCase(), c]));
  for (const tag of list) {
    const exact = lower.get(String(tag).toLowerCase().replace('_', '-'));
    if (exact) return exact;
    const b = base(tag);
    const hit = lower.get(b) ?? supported.find((c) => base(c) === b);
    if (hit) return hit;
  }
  return fallback;
}
