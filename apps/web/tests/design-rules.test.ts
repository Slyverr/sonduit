// Enforces the spacing rules in DESIGN.md so they cannot drift:
//  - no margins anywhere: the parent owns layout through gap and padding
//  - one spacing scale (0, 1, 2, 3, 4, 6): no half steps, no 5/7+, no arbitrary values
import { Glob } from 'bun';
import { describe, expect, test } from 'bun:test';
import { join } from 'node:path';

const SRC = join(import.meta.dir, '..', 'src');
const files = [...new Glob('**/*.{svelte,css,ts}').scanSync({ cwd: SRC })].sort();

// A utility token is preceded by whitespace, a quote, a backtick or a variant colon (md:, rtl:, hover:).
const START = String.raw`(?<![A-Za-z0-9_$./-])`;
const MARGIN = new RegExp(START + String.raw`-?m[trblxyse]?-(?:\d|px\b|auto\b|\[)`, 'g');
const SPACE = new RegExp(START + String.raw`space-[xy]-`, 'g');
const BAD_SCALE = new RegExp(
  START + String.raw`-?(?:p[xytblrse]?|gap(?:-[xy])?)-(?:\d+\.\d+|[5789]|\d{2,}|\[(?![^\]]*(?:env\(|var\(--)))`,
  'g'
);
const CSS_MARGIN = /(?<![-\w])margin(?:-[a-z]+)?\s*:(?!\s*0\s*[;}])/g;

function scan(re: RegExp, text: string) {
  const out: string[] = [];
  text.split('\n').forEach((line, i) => {
    for (const m of line.matchAll(re)) out.push(`line ${i + 1}: ${m[0].trim()}`);
  });
  return out;
}

async function violations(re: RegExp, only: (f: string) => boolean = () => true) {
  const found: string[] = [];
  for (const f of files.filter(only)) {
    const text = await Bun.file(join(SRC, f)).text();
    for (const v of scan(re, text)) found.push(`${f} ${v}`);
  }
  return found;
}

describe('spacing rules', () => {
  test('no margin utilities: the parent controls layout (gap / padding)', async () => {
    expect(await violations(MARGIN)).toEqual([]);
  });

  test('no space-x / space-y utilities: use gap', async () => {
    expect(await violations(SPACE)).toEqual([]);
  });

  test('padding and gap use the scale 0, 1, 2, 3, 4, 6 only', async () => {
    expect(await violations(BAD_SCALE)).toEqual([]);
  });

  test('no margin in CSS (except the reset to 0)', async () => {
    expect(await violations(CSS_MARGIN, (f) => f.endsWith('.css'))).toEqual([]);
  });
});
