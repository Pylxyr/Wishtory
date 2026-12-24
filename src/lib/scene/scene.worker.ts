import { Engine } from './engine';
import type { Memory, SceneCall, SceneNews } from './types';

/** First the page asks whether WebGL2 works here; only then does it hand its canvas over, because it can never take it back. */
export type SceneOrder = { canvas: OffscreenCanvas; memory: Memory | null } | { calls: SceneCall[] } | { stop: true };
export type SceneAnswer = { able: boolean } | SceneNews;

const post = (m: SceneAnswer) => (self as unknown as { postMessage(m: unknown): void }).postMessage(m);
let engine: Engine | null = null;

function able(): boolean {
  try {
    if (typeof requestAnimationFrame !== 'function') return false;
    const gl = new OffscreenCanvas(1, 1).getContext('webgl2');
    gl?.getExtension('WEBGL_lose_context')?.loseContext();
    return !!gl;
  } catch {
    return false;
  }
}

self.onmessage = (e: MessageEvent<SceneOrder>) => {
  const order = e.data;
  try {
    if ('canvas' in order) engine = new Engine(order.canvas, post, order.memory);
    else if ('stop' in order) {
      engine?.destroy();
      engine = null;
      self.close();
    } else for (const [name, ...args] of order.calls) (engine?.[name] as ((...a: unknown[]) => void) | undefined)?.call(engine, ...args);
  } catch {
    // A driver that refuses a program, for example. The page falls back to its still picture.
    engine?.destroy();
    engine = null;
    post({ kind: 'failed' });
  }
};
self.addEventListener('error', () => post({ kind: 'failed' }));

post({ able: able() });
