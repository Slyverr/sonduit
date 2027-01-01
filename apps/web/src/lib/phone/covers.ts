// Covers kept in files on the computer come as `cover:…` references, which only the shell can
// fetch. This swaps them for an address the web view can show.
import type { MediaState } from '../shell.ts';

type CoverBytes = ArrayBuffer | Uint8Array | number[] | null;

/**
 * Returns a function taking the media state: references are replaced by the image's address, or
 * left empty until it is fetched. The last cover is kept.
 */
export function coverCache(
  fetch: (art: string) => Promise<CoverBytes>,
  address: (blob: Blob) => string | Promise<string> = URL.createObjectURL,
  release: (url: string) => void = URL.revokeObjectURL
) {
  let art = '';
  let shown = '';

  async function load(wanted: string) {
    const image = await fetch(wanted).catch(() => null);
    const bytes = Array.isArray(image) ? new Uint8Array(image) : image;
    if (wanted !== art || !bytes?.byteLength) return;
    const next = await address(new Blob([bytes as BlobPart]));
    if (wanted === art) shown = next;
  }

  return (media: MediaState | null): MediaState | null => {
    const track = media?.track;
    if (!media || !track?.art.startsWith('cover:')) return media;
    if (track.art !== art) {
      art = track.art;
      if (shown) release(shown);
      shown = '';
      load(art);
    }
    return { ...media, track: { ...track, art: shown } };
  };
}
