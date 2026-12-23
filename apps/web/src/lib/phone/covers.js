// Covers kept in files on the computer come as `cover:…` references, which only the shell can
// fetch. This swaps them for an address the web view can show.

/**
 * Returns a function taking the media state: references are replaced by the image's address, or
 * left empty until it is fetched. The last cover is kept.
 */
export function coverCache(fetch, address = URL.createObjectURL, release = URL.revokeObjectURL) {
  let art = '';
  let shown = '';

  async function load(wanted) {
    const image = await fetch(wanted).catch(() => null);
    if (wanted !== art || !image?.byteLength) return;
    const next = await address(new Blob([image]));
    if (wanted === art) shown = next;
  }

  return (media) => {
    const track = media?.track;
    if (!track?.art.startsWith('cover:')) return media;
    if (track.art !== art) {
      art = track.art;
      if (shown) release(shown);
      shown = '';
      load(art);
    }
    return { ...media, track: { ...track, art: shown } };
  };
}
