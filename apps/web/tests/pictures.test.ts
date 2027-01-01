import { expect, test } from 'bun:test';
import { pictureKeeper, type KeptPictures } from '../src/lib/phone/pictures.ts';

function storage(saved?: string) {
  const items = new Map<string, string>(saved ? [['sonduit_pictures', saved]] : []);
  return {
    getItem: (key: string) => items.get(key) ?? null,
    setItem: (key: string, value: string) => items.set(key, value),
  };
}

function keeper(store: Pick<Storage, 'getItem' | 'setItem'>, { bytes = 4, clock = { now: 0 } } = {}) {
  const asked: string[] = [];
  const seen: { all: KeptPictures } = { all: {} };
  const answer = { bytes };
  const pictures = pictureKeeper(
    store,
    async (art) => (asked.push(art), new ArrayBuffer(answer.bytes)),
    async () => `data:${asked.at(-1)}`,
    (all) => (seen.all = all),
    () => clock.now
  );
  return { pictures, asked, seen, answer };
}

test('a picture is fetched once, kept between starts and replaced by a new one', async () => {
  const store = storage();
  const first = keeper(store);
  await first.pictures.told({ host: 'desk', art: 'cover:a' });
  await first.pictures.told({ host: 'desk', art: 'cover:a' });
  expect(first.asked).toEqual(['cover:a']);

  const second = keeper(store);
  expect(second.seen.all.desk.image).toBe('data:cover:a');
  await second.pictures.told({ host: 'desk', art: 'cover:a' });
  expect(second.asked).toEqual([]);
  await second.pictures.told({ host: 'desk', art: 'cover:b' });
  expect(second.seen.all.desk.image).toBe('data:cover:b');
});

test('one that does not come is asked for again only after a while', async () => {
  const clock = { now: 0 };
  const { pictures, asked, seen, answer } = keeper(storage(), { bytes: 0, clock });
  await pictures.told({ host: 'desk', art: 'cover:a' });
  await pictures.told({ host: 'desk', art: 'cover:a' });
  expect(asked.length).toBe(1);

  clock.now = 10000;
  answer.bytes = 4;
  await pictures.told({ host: 'desk', art: 'cover:a' });
  expect(seen.all.desk.image).toBe('data:cover:a');
});

test('a computer without a picture any more, or forgotten, loses it', async () => {
  const store = storage();
  const { pictures, seen } = keeper(store);
  await pictures.told({ host: 'desk', art: 'cover:a' });
  await pictures.told({ host: 'laptop', art: 'cover:b' });
  await pictures.told({ host: 'desk', art: '' });
  expect(Object.keys(seen.all)).toEqual(['laptop']);
  pictures.forget('laptop');
  expect(keeper(store).seen.all).toEqual({});
});

test('damaged storage starts over', () => {
  expect(keeper(storage('{')).seen.all).toEqual({});
  expect(keeper(storage('null')).seen.all).toEqual({});
});
