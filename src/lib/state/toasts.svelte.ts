import { asError } from '../backend/client';

export interface Toast { id: number; kind: 'info' | 'ok' | 'error'; text: string }

const STAYS_MS = 5000;
/** More than this at once is noise; the oldest goes first. */
const MOST = 4;

/** Short messages in the corner. A success or a note goes away by itself; an error stays until it is closed. */
class Toasts {
  list = $state.raw<readonly Toast[]>([]);
  #last = 0;
  #timers = new Map<number, ReturnType<typeof setTimeout>>();

  info(text: string): void { this.#add('info', text); }
  ok(text: string): void { this.#add('ok', text); }
  /** Takes any caught value: `catch (e) { toasts.error(e); }`. */
  error(problem: unknown): void { this.#add('error', asError(problem).message); }

  close(id: number): void {
    clearTimeout(this.#timers.get(id));
    this.#timers.delete(id);
    this.list = this.list.filter((t) => t.id !== id);
  }

  /** Keeps every message while somebody is reading or reaching for one, and lets them go again afterwards. */
  hold(): void {
    for (const timer of this.#timers.values()) clearTimeout(timer);
    this.#timers.clear();
  }
  release(): void { for (const t of this.list) this.#expire(t); }

  #add(kind: Toast['kind'], text: string) {
    // The same message twice says nothing new: it only starts its time again.
    const same = this.list.find((t) => t.kind === kind && t.text === text);
    const toast = same ?? { id: ++this.#last, kind, text };
    if (!same) {
      for (const old of this.list.slice(0, Math.max(0, this.list.length + 1 - MOST))) this.close(old.id);
      this.list = [...this.list, toast];
    }
    this.#expire(toast);
  }
  #expire({ id, kind }: Toast) {
    clearTimeout(this.#timers.get(id));
    if (kind !== 'error') this.#timers.set(id, setTimeout(() => this.close(id), STAYS_MS));
  }
}
export const toasts = new Toasts();
