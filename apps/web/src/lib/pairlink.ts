// The link in the desktop's QR code, which opens the phone app with the pairing filled in.
const SCHEMES = ['sonduit', 'sonduit-next'];

export interface PairParams {
  address: string;
  pin: string;
  key: string;
}

export const formatHostPort = (address: string, port: number) =>
  address.includes(':') && !address.startsWith('[') ? `[${address}]:${port}` : `${address}:${port}`;

export const pairLink = ({ address, pin, key }: PairParams, scheme = 'sonduit') =>
  `${scheme}://pair?` + new URLSearchParams({ host: address, pin, key });

/** null for anything that is not a complete pairing link. */
export function parsePairLink(link: string | null | undefined): PairParams | null {
  const prefix = SCHEMES.map((s) => `${s}://pair?`).find((p) => link?.startsWith(p));
  if (!prefix || !link) return null;
  const query = new URLSearchParams(link.slice(prefix.length));
  const [address, pin, key] = ['host', 'pin', 'key'].map((name) => query.get(name) ?? '');
  const valid = /^[\w.\-:[\]]+$/.test(address) && /^\d{6}$/.test(pin) && /^[0-9a-f]{64}$/i.test(key);
  return valid ? { address, pin, key } : null;
}
