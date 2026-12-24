import { MEASURE_SIZE, measurePixels, type Art } from './measure-pixels';

/** Either an address to read here, or a picture the page has already read and scaled. */
export type MeasureJob = { id: number; url: string } | { id: number; bitmap: ImageBitmap; sourceWidth: number };
/** `art` null with `unread` set means: this worker could not read the address, the page may try. */
export type MeasureAnswer = { id: number; art: Art | null; unread?: boolean };

const post = (a: MeasureAnswer) => (self as unknown as { postMessage(m: unknown): void }).postMessage(a);

function pixels(bitmap: ImageBitmap): ImageData {
  const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.drawImage(bitmap, 0, 0);
  bitmap.close();
  return ctx.getImageData(0, 0, canvas.width, canvas.height);
}

async function read(url: string): Promise<{ bitmap: ImageBitmap; sourceWidth: number }> {
  const answer = await fetch(url, { mode: 'cors', credentials: 'omit', cache: 'force-cache', signal: AbortSignal.timeout(30_000) });
  if (!answer.ok) throw new Error(`HTTP ${answer.status}`);
  const full = await createImageBitmap(await answer.blob());
  const k = Math.min(1, MEASURE_SIZE / Math.max(full.width, full.height));
  const sourceWidth = full.width;
  const bitmap = await createImageBitmap(full, {
    resizeWidth: Math.max(1, Math.round(full.width * k)),
    resizeHeight: Math.max(1, Math.round(full.height * k)),
    resizeQuality: 'medium'
  });
  full.close();
  return { bitmap, sourceWidth };
}

self.onmessage = async (e: MessageEvent<MeasureJob>) => {
  const job = e.data;
  let source: { bitmap: ImageBitmap; sourceWidth: number };
  try {
    source = 'url' in job ? await read(job.url) : job;
  } catch {
    return post({ id: job.id, art: null, unread: true });
  }
  try {
    const { data, width, height } = pixels(source.bitmap);
    post({ id: job.id, art: measurePixels(data, width, height, source.sourceWidth) });
  } catch {
    post({ id: job.id, art: null });
  }
};
