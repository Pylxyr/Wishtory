import type { Attachment } from 'svelte/attachments';
import { SvelteMap } from 'svelte/reactivity';
import { artSrc } from '../backend/client';
import { artShape } from '../domain/art-shape';

/** In dots. Of a thing, enough for the widest place a small picture has, on a screen with two dots to a pixel; of everything
    else, enough for one that has a size of its own. */
const WIDE = { thing: 224, other: 128 };
/** The side of a square over the side of the one that fits into its circle: by as much a round portrait is made larger. */
const ROUND = 1.42;

const made = new SvelteMap<string, ImageBitmap | null>();
/** Those that were asked for, and what tells whoever waits for one. */
const asked = new Map<string, { there: Promise<void>; say: () => void }>();
let worker: Worker | null = null, broken = false;

/**
 * A small copy of a picture, by its address. A file that is made several times smaller in one step gets ragged, and for Light
 * Cones there is no small file at all: a wall of a hundred would load and unpack a hundred posters to show stamps, and the page
 * would stand still when the browser clears them away. So a worker reads the file, and the page only gets the copy. undefined
 * until that has come; null when there is none, and then the file itself has to do.
 */
export const copyOf = (url: string): ImageBitmap | null | undefined => made.get(url);

function has(url: string, copy: ImageBitmap | null) {
  if (made.has(url)) return;
  made.set(url, copy);
  asked.get(url)?.say();
}

/** Makes it once, whoever asks. */
export function makeCopy(url: string): Promise<void> {
  const before = asked.get(url);
  if (before) return before.there;
  let say = () => {};
  const there = new Promise<void>((done) => { say = done; });
  asked.set(url, { there, say });
  try {
    if (broken) throw new Error('No copies can be made');
    if (!worker) {
      worker = new Worker(new URL('./small-copy.worker.ts', import.meta.url), { type: 'module' });
      worker.onmessage = ({ data }: MessageEvent<{ url: string; copy: ImageBitmap | null }>) => has(data.url, data.copy);
      worker.onerror = () => {
        broken = true;
        for (const one of asked.keys()) has(one, null);
      };
    }
    worker.postMessage({ url, src: artSrc(url), wide: artShape(url) === 'thing' ? WIDE.thing : WIDE.other });
  } catch { has(url, null); }
  return there;
}

let near: IntersectionObserver | undefined;
const wants = new WeakMap<Element, string>();
/** Makes the copy when the place comes near the part of the page that is seen, as the browser does it with pictures. TypeScript does not know `scrollMargin` yet. */
export const copyFor = (url: string): Attachment => (place) => {
  near ??= new IntersectionObserver((all) => {
    for (const { isIntersecting, target } of all) if (isIntersecting) void makeCopy(wants.get(target)!);
  }, { rootMargin: '1250px', scrollMargin: '1250px' } as IntersectionObserverInit);
  wants.set(place, url);
  near.observe(place);
  return () => near?.unobserve(place);
};

/** How a picture sits in its place: covering it, whole in it, or round and so larger than it. */
export type Fit = 'cover' | 'whole' | 'round';
interface Drawing {
  copy: ImageBitmap; fit: Fit;
  /** The dots of the place; null until the browser has said it. */
  dots: [number, number] | null;
  /** Whether another size is drawn without waiting: the picture is new, and its place can be another one with it. */
  atOnce: boolean;
  rests?: number;
}
const drawings = new WeakMap<Element, Drawing>();

/** A canvas is drawn in the page's own memory: a hundred that each had a place on the graphics card would each be a layer. */
const penOf = (canvas: HTMLCanvasElement) => canvas.getContext('2d', { willReadFrequently: true });

function paint(canvas: HTMLCanvasElement, { copy, fit, dots }: Drawing) {
  const pen = penOf(canvas);
  if (!pen || !dots) return;
  const [wide, high] = dots;
  if (canvas.width !== wide || canvas.height !== high) Object.assign(canvas, { width: wide, height: high }); // which empties it
  else pen.clearRect(0, 0, wide, high);
  pen.imageSmoothingQuality = 'medium'; // it goes to a small size in steps, which stays clean
  const across = wide / copy.width, down = high / copy.height;
  const scale = fit === 'whole' ? Math.min(across, down) : Math.max(across, down) * (fit === 'round' ? ROUND : 1);
  pen.drawImage(copy, (wide - copy.width * scale) / 2, (high - copy.height * scale) / 2, copy.width * scale, copy.height * scale);
}

let sizes: ResizeObserver | undefined;
/**
 * Hears how many dots a canvas has on the screen, which nothing has to lay out the page to say. The first size is drawn in the
 * same frame. A later one is drawn when it has rested: a window that is dragged says a new one all the time.
 */
function measure(canvas: HTMLCanvasElement) {
  sizes ??= new ResizeObserver((all) => {
    for (const { target, contentRect, devicePixelContentBoxSize } of all) {
      const drawing = drawings.get(target);
      if (!drawing || !(target instanceof HTMLCanvasElement)) continue;
      const box = devicePixelContentBoxSize?.[0]; // WebKit does not say it
      const wide = box?.inlineSize ?? Math.round(contentRect.width * devicePixelRatio);
      const high = box?.blockSize ?? Math.round(contentRect.height * devicePixelRatio);
      if (!wide || !high) continue; // hidden, or gone
      clearTimeout(drawing.rests);
      const first = !drawing.dots;
      if (!first && target.width === wide && target.height === high) continue;
      const draw = () => {
        drawing.dots = [wide, high];
        paint(target, drawing);
      };
      if (first || drawing.atOnce) draw();
      else drawing.rests = window.setTimeout(draw, 100);
      drawing.atOnce = false;
    }
  });
  try { sizes.observe(canvas, { box: 'device-pixel-content-box' }); } catch { sizes.observe(canvas); }
}

/**
 * Draws a copy into a canvas that gets exactly the dots of its place. `size` is what the place is asked to be: another one
 * means another place, which is drawn at once like a new picture.
 */
export const draws = (copy: ImageBitmap, fit: Fit, size: number | 'place'): Attachment<HTMLCanvasElement> => (canvas) => {
  const before = drawings.get(canvas);
  if (!before) {
    drawings.set(canvas, { copy, fit, dots: null, atOnce: true });
    measure(canvas);
    return;
  }
  Object.assign(before, { copy, fit, atOnce: true });
  paint(canvas, before);
};

/** Draws a copy into its canvas as large as it is; the styles give it its size. */
export const drawsAsItIs = (copy: ImageBitmap): Attachment<HTMLCanvasElement> => (canvas) => {
  Object.assign(canvas, { width: copy.width, height: copy.height });
  penOf(canvas)?.drawImage(copy, 0, 0);
};
