import { asError } from '../backend/client';
import type { ApiError } from '../backend/types.gen';

export interface Toast {
  id: number; kind: 'info' | 'ok' | 'error'; text: string;
  /** Set when the message cannot say what to do about it, so that its details can be copied for a report. */
  problem?: ApiError;
}

/** Long enough to finish what one was doing and then read it. */
const STAYS_MS = 10_000;
/** Problems inside Wishtory or a game's server; the others are about something the person can put right. */
const UNEXPECTED: readonly ApiError['code'][] = ['database', 'api', 'other'];
/** Whether a message about it cannot say what to do, so that "Copy error details" belongs beside it. */
export const isUnexpected = (problem: ApiError): boolean => UNEXPECTED.includes(problem.code);
/** More than this at once is noise. The oldest goes first, but never an error: nobody can have read it before it is closed. */
const MOST = 4;

/** Short messages in the corner. A success or a note goes away by itself; an error stays until it is closed. */
class Toasts {
  list = $state.raw<readonly Toast[]>([]);
  #last = 0;
  #timers = new Map<number, ReturnType<typeof setTimeout>>();

  info(text: string): void { this.#add('info', text); }
  ok(text: string): void { this.#add('ok', text); }
  /** Takes any caught value: `catch (e) { toasts.error(e); }`. */
  error(caught: unknown): void {
    const problem = asError(caught);
    this.#add('error', problem.message, isUnexpected(problem) ? problem : undefined);
  }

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

  #add(kind: Toast['kind'], text: string, problem?: ApiError) {
    // The same message twice says nothing new: it only starts its time again.
    const same = this.list.find((t) => t.kind === kind && t.text === text);
    const toast = same ?? { id: ++this.#last, kind, text, problem };
    if (!same) {
      const tooMany = this.list.length + 1 - MOST;
      for (const old of this.list.filter((t) => t.kind !== 'error').slice(0, Math.max(0, tooMany))) this.close(old.id);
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
