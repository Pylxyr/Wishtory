import type { SceneAnswer, SceneOrder } from './scene.worker';
import type { Memory, SceneCall, SceneNews } from './types';

export interface Host {
  call(...call: SceneCall): void;
  destroy(): void;
}

/** What the last look around found out, so that the next backdrop in this window starts without asking again. */
let workerWorks: boolean | null = null;
const ANSWER_TIME = 4000;

function startWorker(): Promise<Worker | null> {
  if (workerWorks === false || typeof Worker === 'undefined' || !('transferControlToOffscreen' in HTMLCanvasElement.prototype))
    return Promise.resolve(null);
  return new Promise((resolve) => {
    let worker: Worker;
    const done = (works: boolean) => {
      clearTimeout(timer);
      worker.onmessage = worker.onerror = null;
      workerWorks = works;
      if (!works) worker.terminate();
      resolve(works ? worker : null);
    };
    const timer = setTimeout(() => done(false), ANSWER_TIME);
    try {
      worker = new Worker(new URL('./scene.worker.ts', import.meta.url), { type: 'module' });
    } catch {
      clearTimeout(timer);
      workerWorks = false;
      return resolve(null);
    }
    worker.onmessage = (e: MessageEvent<SceneAnswer>) => {
      if ('able' in e.data) done(e.data.able);
    };
    worker.onerror = () => done(false);
  });
}

/**
 * Starts a scene on this canvas, in a worker where one can draw and on the page where not. Null when nothing here can draw it.
 * `gone` says whether the page has moved on while this was waiting; the canvas is not touched in that case.
 */
export async function openScene(
  canvas: HTMLCanvasElement,
  memory: Memory | null,
  tell: (news: SceneNews) => void,
  gone: () => boolean
): Promise<Host | null> {
  const worker = await startWorker();
  if (gone()) {
    worker?.terminate();
    return null;
  }
  if (worker) {
    const send = (order: SceneOrder, move: Transferable[] = []) => worker.postMessage(order, move);
    worker.onmessage = (e: MessageEvent<SceneAnswer>) => {
      if ('kind' in e.data) tell(e.data);
    };
    worker.onerror = () => tell({ kind: 'failed' });
    const off = canvas.transferControlToOffscreen();
    send({ canvas: off, memory }, [off]);
    // Calls made in one go travel together, so the worker never draws half a change.
    let batch: SceneCall[] = [];
    return {
      call: (...call) => {
        if (batch.push(call) === 1)
          queueMicrotask(() => {
            send({ calls: batch });
            batch = [];
          });
      },
      destroy: () => {
        worker.onmessage = worker.onerror = null;
        send({ stop: true });
        setTimeout(() => worker.terminate(), 1000);
      }
    };
  }
  try {
    const { Engine } = await import('./engine');
    if (gone()) return null;
    const engine = new Engine(canvas, tell, memory);
    return {
      call: (name, ...args) => {
        try {
          (engine[name] as (...a: unknown[]) => void)(...args);
        } catch {
          tell({ kind: 'failed' });
        }
      },
      destroy: () => engine.destroy()
    };
  } catch {
    return null;
  }
}
