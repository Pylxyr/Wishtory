import type { Attachment } from 'svelte/attachments';
import { SvelteMap } from 'svelte/reactivity';

const made = new SvelteMap<string, ImageBitmap | null>();
/** Those that were asked for, and what tells whoever waits for one. */
const asked = new Map<string, { there: Promise<void>; say: () => void }>();
let worker: Worker | null = null;

/**
 * A small copy of a large file. For Light Cones there is no small file, and a wall of a hundred would load and unpack a hundred
 * posters to show stamps, and the page would stand still when the browser clears them away. So a worker reads the file, and the
 * page only gets the copy. undefined until that has come; null when there is none, and then the file itself has to do.
 */
export const copyOf = (src: string): ImageBitmap | null | undefined => made.get(src);

function has(src: string, copy: ImageBitmap | null) {
  if (made.has(src)) return;
  made.set(src, copy);
  asked.get(src)?.say();
}

/** Makes it once, whoever asks. */
export function makeCopy(src: string): Promise<void> {
  const before = asked.get(src);
  if (before) return before.there;
  let say = () => {};
  const there = new Promise<void>((done) => { say = done; });
  asked.set(src, { there, say });
  try {
    if (!worker) {
      worker = new Worker(new URL('./small-copy.worker.ts', import.meta.url), { type: 'module' });
      worker.onmessage = ({ data }: MessageEvent<{ src: string; copy: ImageBitmap | null }>) => has(data.src, data.copy);
      worker.onerror = () => { for (const one of asked.keys()) has(one, null); };
    }
    worker.postMessage(src);
  } catch { has(src, null); }
  return there;
}

let near: IntersectionObserver | undefined;
const wants = new WeakMap<Element, string>();
/** Makes the copy when the place comes near the part of the page that is seen, as the browser does it with pictures. TypeScript does not know `scrollMargin` yet. */
export const copyFor = (src: string): Attachment => (place) => {
  near ??= new IntersectionObserver((all) => {
    for (const { isIntersecting, target } of all) if (isIntersecting) void makeCopy(wants.get(target)!);
  }, { rootMargin: '1250px', scrollMargin: '1250px' } as IntersectionObserverInit);
  wants.set(place, src);
  near.observe(place);
  return () => near?.unobserve(place);
};

/** Draws a copy into its canvas, in the page's own memory: a hundred that each had a place on the graphics card would each be a layer. */
export const draws = (copy: ImageBitmap): Attachment<HTMLCanvasElement> => (canvas) => {
  Object.assign(canvas, { width: copy.width, height: copy.height });
  canvas.getContext('2d', { willReadFrequently: true })?.drawImage(copy, 0, 0);
};
