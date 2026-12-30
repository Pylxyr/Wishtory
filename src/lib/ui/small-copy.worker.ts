const post = (answer: { url: string; copy: ImageBitmap | null }) => (self as unknown as { postMessage(m: unknown, hands?: Transferable[]): void }).postMessage(answer, answer.copy ? [answer.copy] : []);

interface Wanted { url: string; src: string; wide: number }

/** Reading and unpacking go three at a time: more would take the processor from the page while it opens. */
const lines: Promise<unknown>[] = [Promise.resolve(), Promise.resolve(), Promise.resolve()];
let next = 0;
function inLine<T>(work: () => Promise<T>): Promise<T> {
  const line = next++ % lines.length;
  const done = lines[line].then(work);
  lines[line] = done.catch(() => {});
  return done;
}

/** Fetches at once, whatever else is on its way: a file that is late or never comes holds up no other. */
async function make({ url, src, wide }: Wanted) {
  try {
    const answer = await fetch(src, { mode: 'cors', credentials: 'omit', cache: 'force-cache', signal: AbortSignal.timeout(30_000) });
    if (!answer.ok) throw new Error(`HTTP ${answer.status}`);
    post({ url, copy: await inLine(async () => createImageBitmap(await answer.blob(), { resizeWidth: wide, resizeQuality: 'high' })) });
  } catch { post({ url, copy: null }); }
}

self.onmessage = ({ data }: MessageEvent<Wanted>) => void make(data);
