import { beforeEach, expect, test } from 'bun:test';

// Just enough of a browser for the module.
const saved = new Map<string, string | null>();
let full = false;
const page = { glass: false, toggleAttribute: (_: string, on: boolean) => (page.glass = on) };
(globalThis as Record<string, unknown>).$state = (value: unknown) => value;
(globalThis as Record<string, unknown>).document = { documentElement: page };
(globalThis as Record<string, unknown>).localStorage = {
  getItem: (key: string) => saved.get(key) ?? null,
  setItem: (key: string, value: string) => {
    if (full) throw new Error('full');
    saved.set(key, value);
  },
};

const { backdrop, initBackdrop, setBackdrop, setPhoto } = await import('../src/lib/backdrop.svelte.ts');
const { lightness } = await import('../src/lib/picture.ts');

const photo = { image: 'data:image/jpeg;base64,AA==', light: 0.4 };

function open() {
  Object.assign(backdrop, { choice: 'none', photo: null });
  initBackdrop();
}

beforeEach(() => {
  saved.clear();
  full = false;
  open();
});

test('plain until a background is chosen, which is kept', () => {
  expect([backdrop.choice, page.glass]).toEqual(['none', false]);
  setBackdrop('dusk');
  open();
  expect([backdrop.choice, page.glass]).toEqual(['dusk', true]);
  setBackdrop('none');
  expect(page.glass).toBe(false);
});

test('the photo stays while another background is chosen', () => {
  setPhoto(photo);
  setBackdrop('ember');
  open();
  expect(backdrop).toEqual({ choice: 'ember', photo });
});

test('a photo there is no room for changes nothing', () => {
  setBackdrop('aurora');
  full = true;
  expect(() => setPhoto(photo)).toThrow();
  expect(backdrop).toEqual({ choice: 'aurora', photo: null });
});

test('damaged storage and backgrounds that are gone leave it plain', () => {
  const bad: [string, string | null][] = [
    ['photo', 'not json'],
    ['photo', 'null'],
    ['photo', JSON.stringify({ image: photo.image })],
    ['photo', JSON.stringify({ image: photo.image, light: 'bright' })],
    ['nebula', null],
  ];
  for (const [choice, image] of bad) {
    saved.set('sonduit_backdrop', choice);
    saved.set('sonduit_backdrop_photo', image);
    open();
    expect(backdrop).toEqual({ choice: 'none', photo: null });
  }
});

test('lightness goes from black to white, green weighing the most', () => {
  expect(lightness([0, 0, 0, 255])).toBe(0);
  expect(lightness([255, 255, 255, 255, 0, 0, 0, 255])).toBe(0.5);
  expect(lightness([0, 255, 0, 255])).toBeGreaterThan(lightness([255, 0, 0, 255]));
});
