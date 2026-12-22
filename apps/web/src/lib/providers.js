const NAMES = { 'github.com': 'GitHub Sponsors', 'ko-fi.com': 'Ko-fi' };

/** The name shown on the button that opens a funding link. */
export function providerName(url) {
  const { hostname } = new URL(url);
  return NAMES[hostname] ?? hostname;
}
