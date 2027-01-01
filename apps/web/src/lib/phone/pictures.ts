// The pictures of the computers' users. Each is fetched once and kept, so it also shows while its
// computer is away.
import type { PictureRef } from '../shell.ts';

export interface KeptPicture {
  art: string;
  image: string;
}

export type KeptPictures = Record<string, KeptPicture>;

type CoverBytes = ArrayBuffer | Uint8Array | number[] | null;

const KEY = 'sonduit_pictures';
/** Before asking again for one that did not come. */
const RETRY_MS = 10000;

function load(storage: Pick<Storage, 'getItem'>): KeptPictures {
  try {
    const raw = storage.getItem(KEY);
    const saved = raw ? JSON.parse(raw) : null;
    return saved && typeof saved === 'object' ? (saved as KeptPictures) : {};
  } catch {
    // Damaged storage: they are fetched again.
    return {};
  }
}

/**
 * `fetch` gets the bytes behind a reference and `shrink` makes the address to show of them.
 * `changed` is given all the pictures, `{ art, image }` by computer id, whenever they change.
 */
export function pictureKeeper(
  storage: Pick<Storage, 'getItem' | 'setItem'>,
  fetch: (art: string) => Promise<CoverBytes>,
  shrink: (file: Blob) => Promise<string>,
  changed: (all: KeptPictures) => void,
  now = Date.now
) {
  let kept = load(storage);
  let asked = '';
  let askedAt = 0;

  function keep(next: KeptPictures) {
    kept = next;
    changed(kept);
    try {
      storage.setItem(KEY, JSON.stringify(kept));
    } catch {
      // Storage is full: kept until the app closes.
    }
  }

  function forget(host: string) {
    if (!kept[host]) return;
    keep(Object.fromEntries(Object.entries(kept).filter(([id]) => id !== host)));
  }

  changed(kept);
  return {
    forget,
    /** Takes what a computer says of its picture: a reference, empty when it has none. */
    async told({ host, art }: PictureRef) {
      if (!art) return forget(host);
      if (kept[host]?.art === art || (asked === art && now() - askedAt < RETRY_MS)) return;
      asked = art;
      askedAt = now();
      const raw = await fetch(art).catch(() => null);
      const bytes = Array.isArray(raw) ? new Uint8Array(raw) : raw;
      const image = bytes?.byteLength ? await shrink(new Blob([bytes as BlobPart])).catch(() => '') : '';
      if (image && asked === art) keep({ ...kept, [host]: { art, image } });
    },
  };
}
