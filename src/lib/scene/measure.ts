import { artSrc } from '../backend/client';
import type { Art } from './measure-pixels';
import { MEASURE_SIZE, measurePixels } from './measure-pixels';
import type { MeasureAnswer, MeasureJob } from './measure.worker';

export type { Art, Box } from './measure-pixels';

/** Raise the number when the measuring changes, so old answers are dropped. */
const KEY = 'wishtory.art.v2';
const KEEP = 400;
/** After a failure the same address is not asked for again until this much time has passed. */
const RETRY_AFTER = 60_000;
/** An idle worker goes away after this long. */
const IDLE = 30_000;

/** [r, g, b, r, g, b, x0, y0, x1, y1, painting], colours in whole steps of 1/255 and the box in thousandths. */
type Packed = number[];

export const pack = (a: Art): Packed => [
  ...a.hues.flat().map((v) => Math.round(v * 255)),
  ...[a.box.x0, a.box.y0, a.box.x1, a.box.y1].map((v) => Math.round(v * 1000)),
  a.kind === 'painting' ? 1 : 0
];

export function unpack(p: unknown): Art | null {
  if (!Array.isArray(p) || p.length !== 11 || !p.every((v) => typeof v === 'number' && Number.isFinite(v))) return null;
  const c = p.slice(0, 6).map((v) => v / 255),
    b = p.slice(6, 10).map((v) => v / 1000);
  return {
    hues: [
      [c[0], c[1], c[2]],
      [c[3], c[4], c[5]]
    ],
    box: { x0: b[0], y0: b[1], x1: b[2], y1: b[3] },
    kind: p[10] ? 'painting' : 'cutout'
  };
}

let stored: Map<string, Packed> | null = null;
let saving: ReturnType<typeof setTimeout> | undefined;
const known = new Map<string, Promise<Art | null>>();

function shelf(): Map<string, Packed> {
  if (stored) return stored;
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    stored = new Map(Array.isArray(raw) ? raw.filter((e) => Array.isArray(e) && typeof e[0] === 'string' && unpack(e[1])) : []);
  } catch {
    stored = new Map();
  }
  return stored;
}

function keep(url: string, art: Art) {
  const s = shelf();
  s.delete(url);
  s.set(url, pack(art));
  while (s.size > KEEP) s.delete(s.keys().next().value!);
  clearTimeout(saving);
  saving = setTimeout(() => {
    try {
      localStorage.setItem(KEY, JSON.stringify([...s]));
    } catch {
      /* storage can be full or unavailable; pictures are then measured again next time */
    }
  }, 500);
}

let worker: Worker | null = null;
let noWorker = false;
let ids = 0;
let idle: ReturnType<typeof setTimeout> | undefined;
const waiting = new Map<number, (a: MeasureAnswer | null) => void>();

function rest() {
  clearTimeout(idle);
  if (waiting.size) return;
  idle = setTimeout(() => {
    worker?.terminate();
    worker = null;
  }, IDLE);
}

/** Null when there is no worker to ask. */
function ask(job: { url: string } | { bitmap: ImageBitmap; sourceWidth: number }): Promise<MeasureAnswer | null> {
  if (noWorker || typeof Worker === 'undefined' || typeof OffscreenCanvas === 'undefined') return Promise.resolve(null);
  try {
    if (!worker) {
      worker = new Worker(new URL('./measure.worker.ts', import.meta.url), { type: 'module' });
      worker.onmessage = (e: MessageEvent<MeasureAnswer>) => {
        waiting.get(e.data.id)?.(e.data);
      };
      worker.onerror = () => {
        noWorker = true;
        worker?.terminate();
        worker = null;
        for (const done of [...waiting.values()]) done(null);
      };
    }
  } catch {
    noWorker = true;
    return Promise.resolve(null);
  }
  const id = ++ids;
  return new Promise((resolve) => {
    waiting.set(id, (a) => {
      waiting.delete(id);
      rest();
      resolve(a);
    });
    worker!.postMessage({ id, ...job } satisfies MeasureJob, 'bitmap' in job ? [job.bitmap] : []);
  });
}

/** For a page whose content policy lets it show a picture but not fetch it: read it as a picture. */
async function throughPage(url: string): Promise<Art | null> {
  const img = new Image();
  img.crossOrigin = 'anonymous';
  img.decoding = 'async';
  img.src = url;
  await img.decode();
  const k = Math.min(1, MEASURE_SIZE / Math.max(img.naturalWidth, img.naturalHeight, 1));
  const w = Math.max(1, Math.round(img.naturalWidth * k)),
    h = Math.max(1, Math.round(img.naturalHeight * k));
  const bitmap = await createImageBitmap(img, { resizeWidth: w, resizeHeight: h, resizeQuality: 'medium' });
  const answer = await ask({ bitmap, sourceWidth: img.naturalWidth });
  if (answer) return answer.art;
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) return null;
  ctx.drawImage(img, 0, 0, w, h);
  return measurePixels(ctx.getImageData(0, 0, w, h).data, w, h, img.naturalWidth);
}

async function measure(url: string): Promise<Art | null> {
  const src = artSrc(url);
  const answer = await ask({ url: src });
  if (answer && !answer.unread) return answer.art;
  return throughPage(src).catch(() => null);
}

/**
 * The two main colours of a picture, the box of its opaque part and whether it is a painting or a cutout. Null when it cannot be
 * read. Safe to call as often as wanted: each address is read once and remembered, over restarts too.
 */
export function measureArt(url: string): Promise<Art | null> {
  if (!url) return Promise.resolve(null);
  const seen = known.get(url);
  if (seen) return seen;
  const old = unpack(shelf().get(url));
  const found = old ? Promise.resolve(old) : measure(url);
  known.set(url, found);
  if (!old) {
    void found.then((art) => {
      if (art) keep(url, art);
      else setTimeout(() => known.delete(url), RETRY_AFTER);
    });
  }
  return found;
}
