const post = (answer: { url: string; copy: ImageBitmap | null }) => (self as unknown as { postMessage(m: unknown, hands?: Transferable[]): void }).postMessage(answer, answer.copy ? [answer.copy] : []);

interface Wanted { url: string; src: string; wide: number }

async function make({ url, src, wide }: Wanted) {
  try {
    const answer = await fetch(src, { mode: 'cors', credentials: 'omit', cache: 'force-cache', signal: AbortSignal.timeout(30_000) });
    if (!answer.ok) throw new Error(`HTTP ${answer.status}`);
    post({ url, copy: await createImageBitmap(await answer.blob(), { resizeWidth: wide, resizeQuality: 'high' }) });
  } catch { post({ url, copy: null }); }
}

/** Three at a time: more would take the processor from the page while it opens. */
const lines = [Promise.resolve(), Promise.resolve(), Promise.resolve()];
let next = 0;
self.onmessage = ({ data }: MessageEvent<Wanted>) => {
  const line = next++ % lines.length;
  lines[line] = lines[line].then(() => make(data));
};
