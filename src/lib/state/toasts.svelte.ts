import { asError } from '../backend/client';
import type { ApiError } from '../backend/types.gen';

export interface Toast {
  id: number; kind: 'info' | 'ok' | 'error'; text: string;
  /** The dialog it stands in, or null for the corner of the window. */
  place: object | null;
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

/**
 * Short messages in the corner, or in the dialog that is open: nothing outside it can be used then, a message as little as
 * the page. A dialog has little room, so one stands there at a time: the last one, and after it the one before. A success or
 * a note goes away by itself once it could be read; an error stays until it is closed.
 */
class Toasts {
  list = $state.raw<readonly Toast[]>([]);
  /** The dialogs that are open, the one in front last. */
  #dialogs: object[] = [];
  #last = 0;
  #timers = new Map<number, ReturnType<typeof setTimeout>>();
  /** Somebody is reading one of them, or reaching for it. */
  #held = false;

  info(text: string): void { this.#add('info', text); }
  ok(text: string): void { this.#add('ok', text); }
  /** Takes any caught value: `catch (e) { toasts.error(e); }`. */
  error(caught: unknown): void {
    const problem = asError(caught);
    this.#add('error', problem.message, isUnexpected(problem) ? problem : undefined);
  }

  close(id: number): void {
    this.#stop(id);
    this.list = this.list.filter((t) => t.id !== id);
    if (!this.list.length) this.#held = false; // whoever was reading has nothing left to let go of
    this.#run();
  }

  /** The one that stands in this dialog now. */
  inDialog(dialog: object): Toast | undefined { return this.list.findLast((t) => t.place === dialog); }

  /** A dialog opens: what comes from now on stands in it. The function this returns says that it has closed. */
  enter(dialog: object): () => void {
    this.#dialogs.push(dialog);
    return () => {
      this.#dialogs = this.#dialogs.filter((d) => d !== dialog);
      const place = this.#dialogs.at(-1) ?? null; // what nobody has closed or read to the end goes on there
      this.list = this.list.map((t) => (t.place === dialog ? { ...t, place } : t));
      this.#run();
    };
  }

  /** Keeps every message, and each that comes meanwhile, until they are let go again. */
  hold(): void {
    this.#held = true;
    this.#run();
  }
  release(): void {
    this.#held = false;
    this.#run();
  }

  #add(kind: Toast['kind'], text: string, problem?: ApiError) {
    // The same message twice says nothing new: it only starts its time again.
    const place = this.#dialogs.at(-1) ?? null, alike = this.list.find((t) => t.kind === kind && t.text === text);
    if (alike && alike.place === place && this.#isShown(alike)) this.#stop(alike.id);
    else {
      if (alike) this.close(alike.id); // it stands where nobody sees it or can reach it now
      const tooMany = this.list.length + 1 - MOST;
      for (const old of this.list.filter((t) => t.kind !== 'error').slice(0, Math.max(0, tooMany))) this.close(old.id);
      this.list = [...this.list, { id: ++this.#last, kind, text, problem, place }];
    }
    this.#run();
  }

  #isShown(toast: Toast): boolean { return !toast.place || toast === this.inDialog(toast.place); }
  /** Time runs only for what can be read: not while somebody reads, and not for what waits behind another in a dialog. */
  #run(): void {
    for (const t of this.list) {
      if (t.kind === 'error' || this.#held || !this.#isShown(t)) this.#stop(t.id);
      else if (!this.#timers.has(t.id)) this.#timers.set(t.id, setTimeout(() => this.close(t.id), STAYS_MS));
    }
  }
  #stop(id: number): void {
    clearTimeout(this.#timers.get(id));
    this.#timers.delete(id);
  }
}
export const toasts = new Toasts();
