import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Art } from './measure-pixels';

const ART: Art = {
  hues: [
    [0.2, 0.4, 0.8],
    [0.6, 0.2, 0]
  ],
  box: { x0: 0.1, y0: 0, x1: 0.9, y1: 1 },
  kind: 'cutout'
};
const KEY = 'wishtory.art.v2';
let store: Record<string, string>;
let asked: string[];

/** Stands in for the measuring worker: answers for addresses that contain "good". */
class FakeWorker {
  onmessage: ((e: { data: unknown }) => void) | null = null;
  postMessage(job: { id: number; url: string }) {
    asked.push(job.url);
    setTimeout(
      () => this.onmessage?.({ data: job.url.includes('good') ? { id: job.id, art: ART } : { id: job.id, art: null, unread: true } }),
      5
    );
  }
  terminate() {}
}

beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers();
  store = {};
  asked = [];
  vi.stubGlobal('localStorage', {
    getItem: (k: string) => store[k] ?? null,
    setItem: (k: string, v: string) => {
      store[k] = v;
    }
  });
  // Compiled for a page, a worker's address is worked out from the page's own. Node has none, and `new Worker` would never be reached.
  vi.stubGlobal('self', { location: 'http://localhost/' });
  vi.stubGlobal('Worker', FakeWorker);
  vi.stubGlobal('OffscreenCanvas', class {});
  vi.stubGlobal(
    'Image',
    class {
      decode() {
        return Promise.reject(new Error('not an image'));
      }
    }
  );
});

const load = () => import('./measure');
async function answer(p: Promise<Art | null>) {
  await vi.advanceTimersByTimeAsync(10);
  return p;
}

describe('measureArt', () => {
  it('packs an answer and gets the same one back', async () => {
    const { pack, unpack } = await load();
    const back = unpack(JSON.parse(JSON.stringify(pack(ART))))!;
    expect(back.kind).toBe('cutout');
    expect(back.box).toEqual(ART.box);
    back.hues.flat().forEach((v, i) => expect(v).toBeCloseTo(ART.hues.flat()[i], 2));
  });
  it('refuses broken stored answers', async () => {
    const { unpack } = await load();
    for (const v of [null, 'x', [], [1, 2, 3], Array(11).fill('1'), Array(11).fill(null)]) expect(unpack(v)).toBeNull();
  });
  it('asks once for each address, however often it is called', async () => {
    const { measureArt } = await load();
    const all = [measureArt('good/a'), measureArt('good/a'), measureArt('good/a')];
    expect(await answer(all[0])).toEqual(ART);
    expect(await all[2]).toEqual(ART);
    expect(asked).toEqual(['good/a']);
  });
  it('remembers over restarts', async () => {
    const first = await load();
    await answer(first.measureArt('good/a'));
    await vi.advanceTimersByTimeAsync(1000);
    expect(store[KEY]).toContain('good/a');
    vi.resetModules();
    const second = await load();
    expect((await second.measureArt('good/a'))?.kind).toBe('cutout');
    expect(asked).toEqual(['good/a']);
  });
  it('starts afresh when the storage holds nonsense', async () => {
    store[KEY] = '{"a":[';
    const { measureArt } = await load();
    expect(await answer(measureArt('good/a'))).toEqual(ART);
  });
  it('is null for a picture nobody can read, does not store that, and tries again later', async () => {
    const { measureArt } = await load();
    expect(await answer(measureArt('bad/a'))).toBeNull();
    await answer(measureArt('bad/a'));
    expect(asked.length).toBe(1);
    await vi.advanceTimersByTimeAsync(61_000);
    expect(store[KEY] ?? '').not.toContain('bad/a');
    await answer(measureArt('bad/a'));
    expect(asked.length).toBe(2);
  });
  it('is null without an address', async () => {
    const { measureArt } = await load();
    expect(await measureArt('')).toBeNull();
  });
});
