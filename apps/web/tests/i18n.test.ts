// Text rules (DESIGN.md → "Text"): short strings, the same limits in every language, and no key
// or placeholder missing from any locale. A string over budget fails here, not in the UI.
import { describe, expect, test } from 'bun:test';
import { Glob } from 'bun';
import { join } from 'node:path';

const DIR = join(import.meta.dir, '..', 'src', 'lib', 'i18n');
const LOCALES = ['en', 'fr', 'es', 'ar'];
const data = Object.fromEntries(
  await Promise.all(LOCALES.map(async (l) => [l, await Bun.file(join(DIR, l + '.json')).json()]))
);

function flat(obj: Record<string, unknown>, prefix = ''): [string, string][] {
  return Object.entries(obj).flatMap(([k, v]) =>
    v && typeof v === 'object' ? flat(v as Record<string, unknown>, prefix + k + '.') : [[prefix + k, String(v)]]
  );
}
const maps = Object.fromEntries(LOCALES.map((l) => [l, new Map(flat(data[l] as Record<string, unknown>))]));

// Characters allowed per kind of string. Order matters: first match wins.
const BUDGETS: [RegExp, number, string][] = [
  // Three buttons share the notification's width.
  [/^background\.(mic|speaker|muted|end)$/, 9, 'notification button'],
  [/^nav\./, 12, 'tab label'],
  [/^live\.phone$/, 12, 'route endpoint'], // sits next to a host name in one line
  [/^smart\.\w+Row$/, 26, 'reason in a channel row'],
  [/^smart\./, 60, 'status notice'],
  [/(Body|Desc)$/, 110, 'dialog body'], // a short paragraph
  [/(Hint)$/, 48, 'hint'],
  [/./, 26, 'label'],
];
// Row descriptions are held to the stricter 48 below.
const ROW_DESC = /^(tuning|desktop|settings|devices|live|app)\..*Desc$/;

function budgetFor(key: string): [number, string] {
  if (ROW_DESC.test(key)) return [48, 'row description'];
  for (const [re, n, name] of BUDGETS) if (re.test(key)) return [n, name];
  return [26, 'label'];
}

describe('locale files', () => {
  test('every locale has exactly the same keys as English', () => {
    const en = [...maps.en.keys()].sort();
    for (const l of LOCALES.slice(1)) expect([...maps[l].keys()].sort()).toEqual(en);
  });

  test('placeholders ({name}) match English in every locale', () => {
    const ph = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
    const bad: string[] = [];
    for (const [k, v] of maps.en)
      for (const l of LOCALES.slice(1)) {
        if (JSON.stringify(ph(v)) !== JSON.stringify(ph(maps[l].get(k) ?? ''))) bad.push(l + ' ' + k);
      }
    expect(bad).toEqual([]);
  });

  test('no empty strings', () => {
    const empty: string[] = [];
    for (const l of LOCALES) for (const [k, v] of maps[l]) if (!v.trim()) empty.push(l + ' ' + k);
    expect(empty).toEqual([]);
  });
});

describe('text budgets', () => {
  for (const l of LOCALES) {
    test(l + ': every string fits its budget', () => {
      const over: string[] = [];
      for (const [k, v] of maps[l]) {
        const [max, kind] = budgetFor(k);
        // Placeholders render as a few characters, so count them as 4.
        const len = [...v.replace(/\{\w+\}/g, 'xxxx')].length;
        if (len > max) over.push(l + ' ' + k + ' (' + len + '/' + max + ' ' + kind + '): ' + v);
      }
      expect(over).toEqual([]);
    });
  }
});

describe('use', () => {
  const SRC = join(import.meta.dir, '..', 'src');
  const code = Promise.all(
    [...new Glob('**/*.{svelte,ts}').scanSync({ cwd: SRC })].map((f) => Bun.file(join(SRC, f)).text())
  ).then((texts) => texts.join('\n'));
  // Built at run time by statusKey().
  const STATES = ['connected', 'connecting', 'disconnected', 'offline', 'online'].map((s) => 'common.' + s);

  test('every string is used somewhere', async () => {
    const source = await code;
    const unused = [...maps.en.keys()].filter((k) => !STATES.includes(k) && !source.includes(`'${k}'`));
    expect(unused).toEqual([]);
  });

  test('every key the screens ask for exists', async () => {
    const asked = [...(await code).matchAll(/(?:\$t\(|label: )'([a-z]+\.\w+)'/g)].map((m) => m[1]);
    expect(asked.length).toBeGreaterThan(20);
    expect(asked.filter((k) => !maps.en.has(k))).toEqual([]);
  });
});
