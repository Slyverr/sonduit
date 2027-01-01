// Whether a newer version is published. Asked only when the user presses the button: nothing
// is sent or fetched on its own.
import { REPOSITORY_URL } from './config.ts';

const API = REPOSITORY_URL.replace('https://github.com/', 'https://api.github.com/repos/') + '/releases/latest';

export interface UpdateInfo {
  version: string;
  url: string;
}

/** Compares `x.y.z` versions, with or without a leading `v`. */
export function isNewer(candidate: string, current: string) {
  const parts = (version: string) =>
    version
      .replace(/^v|-.*$/g, '')
      .split('.')
      .map(Number);
  const [a, b] = [parts(candidate), parts(current)];
  const differs = [0, 1, 2].find((i) => a[i] !== b[i]);
  return differs !== undefined && a[differs] > b[differs];
}

/** The newer release as `{ version, url }`, or null when `current` is the latest. */
export async function findUpdate(current: string): Promise<UpdateInfo | null> {
  const response = await fetch(API, { headers: { Accept: 'application/vnd.github+json' } });
  if (!response.ok) throw new Error(`GitHub answered ${response.status}`);
  const release = (await response.json()) as { tag_name: string; html_url: string };
  if (!isNewer(release.tag_name, current)) return null;
  return { version: release.tag_name.replace(/^v/, ''), url: release.html_url };
}
