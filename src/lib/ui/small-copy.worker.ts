/** In dots: enough for the widest place a small picture has, on a screen with two dots to a pixel. */
const WIDE = 224;

const post = (answer: { src: string; copy: ImageBitmap | null }) => (self as unknown as { postMessage(m: unknown, hands?: Transferable[]): void }).postMessage(answer, answer.copy ? [answer.copy] : []);

async function make(src: string) {
  try {
    const answer = await fetch(src, { mode: 'cors', credentials: 'omit', cache: 'force-cache', signal: AbortSignal.timeout(30_000) });
    if (!answer.ok) throw new Error(`HTTP ${answer.status}`);
    post({ src, copy: await createImageBitmap(await answer.blob(), { resizeWidth: WIDE, resizeQuality: 'high' }) });
  } catch { post({ src, copy: null }); }
}

/** Three at a time: more would take the processor from the page while it opens. */
const lines = [Promise.resolve(), Promise.resolve(), Promise.resolve()];
let next = 0;
self.onmessage = ({ data }: MessageEvent<string>) => {
  const line = next++ % lines.length;
  lines[line] = lines[line].then(() => make(data));
};
