// The pictures of the computers' users. Each is fetched once and kept, so it also shows while its
// computer is away.
const KEY = 'sonduit_pictures';
/** Before asking again for one that did not come. */
const RETRY_MS = 10000;

function load(storage) {
  try {
    const saved = JSON.parse(storage.getItem(KEY));
    return saved && typeof saved === 'object' ? saved : {};
  } catch {
    // Damaged storage: they are fetched again.
    return {};
  }
}

/**
 * `fetch` gets the bytes behind a reference and `shrink` makes the address to show of them.
 * `changed` is given all the pictures, `{ art, image }` by computer id, whenever they change.
 */
export function pictureKeeper(storage, fetch, shrink, changed, now = Date.now) {
  let kept = load(storage);
  let asked = '';
  let askedAt = 0;

  function keep(next) {
    kept = next;
    changed(kept);
    try {
      storage.setItem(KEY, JSON.stringify(kept));
    } catch {
      // Storage is full: kept until the app closes.
    }
  }

  function forget(host) {
    if (!kept[host]) return;
    keep(Object.fromEntries(Object.entries(kept).filter(([id]) => id !== host)));
  }

  changed(kept);
  return {
    forget,
    /** Takes what a computer says of its picture: a reference, empty when it has none. */
    async told({ host, art }) {
      if (!art) return forget(host);
      if (kept[host]?.art === art || (asked === art && now() - askedAt < RETRY_MS)) return;
      asked = art;
      askedAt = now();
      const bytes = await fetch(art).catch(() => null);
      const image = bytes?.byteLength && (await shrink(new Blob([bytes])).catch(() => ''));
      if (image && asked === art) keep({ ...kept, [host]: { art, image } });
    },
  };
}
