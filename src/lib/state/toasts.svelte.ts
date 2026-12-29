import { asError } from '../backend/client';
import type { ApiError } from '../backend/types.gen';

/** The dialog a message stands in, or null for the corner of the window. */
type Place = object | null;
export interface Toast {
  id: number; kind: 'info' | 'ok' | 'error'; text: string;
  place: Place;
  about?: string;
  /** Set when the message cannot say what to do about it, so that its details can be copied for a report. */
  problem?: ApiError;
}
interface Said {
  /**
   * The action it answers, by a name that only this action has: "nickname". When that works its error goes, and when it fails
   * again the newer error takes the place of the one before.
   */
  about?: string;
}
/** What is to be seen in one place: the notes, one error, and behind it those that nobody has closed yet, the oldest first. */
export interface Standing { calm: readonly Toast[]; error: Toast | undefined; waiting: readonly Toast[] }

/** Long enough to finish what one was doing and then read it. */
const STAYS_MS = 10_000;
/** Problems inside Wishtory or a game's server; the others are about something the person can put right. */
const UNEXPECTED: readonly ApiError['code'][] = ['database', 'api', 'other'];
/** Whether a message about it cannot say what to do, so that "Copy error details" belongs beside it. */
export const isUnexpected = (problem: ApiError): boolean => UNEXPECTED.includes(problem.code);
/** More than this at once is noise. The oldest note goes first, and never an error: nobody can have read it before it is closed. */
const MOST = 3;

/**
 * Short messages in the corner, or in the dialog that is open: nothing outside it can be used then, a message as little as
 * the page. A success or a note goes away by itself once it could be read. An error stays until somebody closes it or until
 * its action has worked. Nothing else that is said hides it: notes stand beside it, and of several errors the newest stands
 * and counts the others.
 */
class Toasts {
  list = $state.raw<readonly Toast[]>([]);
  /** The dialogs that are open, the one in front last. */
  #dialogs: object[] = [];
  #last = 0;
  #timers = new Map<number, ReturnType<typeof setTimeout>>();
  /** Where somebody is reading, or reaching for a message. */
  #held = new Set<Place>();

  info(text: string, said?: Said): void { this.#add({ kind: 'info', text, about: said?.about }); }
  ok(text: string, said?: Said): void { this.#add({ kind: 'ok', text, about: said?.about }); }
  /** Takes any caught value: `catch (e) { toasts.error(e, { about: 'nickname' }); }`. */
  error(caught: unknown, said?: Said): void {
    const problem = asError(caught);
    this.#add({ kind: 'error', text: problem.message, problem: isUnexpected(problem) ? problem : undefined, about: said?.about });
  }
  /** For an action that has worked and says so somewhere else: its error goes. */
  settled(about: string): void {
    for (const t of this.list) if (t.kind === 'error' && t.about === about) this.close(t.id);
  }

  close(id: number): void {
    this.#stop(id);
    const place = this.list.find((t) => t.id === id)?.place;
    this.list = this.list.filter((t) => t.id !== id);
    if (place !== undefined && !this.list.some((t) => t.place === place)) this.#held.delete(place); // whoever was reading has nothing left to let go of
    this.#run();
  }

  /** A dialog has room for one note only: the last one, and after it the one before. */
  standing(place: Place): Standing {
    const here = this.list.filter((t) => t.place === place), calm = here.filter((t) => t.kind !== 'error'), errors = here.filter((t) => t.kind === 'error');
    return { calm: place ? calm.slice(-1) : calm, error: errors.at(-1), waiting: errors.slice(0, -1) };
  }

  /** A dialog opens: what comes from now on stands in it. The function this returns says that it has closed. */
  enter(dialog: object): () => void {
    this.#dialogs.push(dialog);
    this.#run();
    return () => {
      this.#dialogs = this.#dialogs.filter((d) => d !== dialog);
      this.#held.delete(dialog);
      this.list = this.list.map((t) => (t.place === dialog ? { ...t, place: this.#front } : t)); // what nobody has closed or read to the end goes on there
      this.#run();
    };
  }

  /** Keeps the messages of a place, and each that comes there meanwhile, until they are let go again. */
  hold(place: Place = null): void {
    this.#held.add(place);
    this.#run();
  }
  release(place: Place = null): void {
    this.#held.delete(place);
    this.#run();
  }

  #add(said: Omit<Toast, 'id' | 'place'>) {
    const { kind, text, about } = said, place = this.#front;
    // The same message twice says nothing new: it only starts its time again. Two actions can fail with the same words.
    const alike = this.list.find((t) => t.kind === kind && t.text === text && (kind !== 'error' || t.about === about));
    if (about) for (const t of this.list) if (t !== alike && t.kind === 'error' && t.about === about) this.close(t.id);
    if (alike && this.#isShown(alike)) this.#stop(alike.id);
    else {
      if (alike) this.close(alike.id); // it stands where nobody sees it or can reach it now
      this.list = [...this.list, { ...said, id: ++this.#last, place }];
      const here = this.list.filter((t) => t.place === place), calm = here.filter((t) => t.kind !== 'error');
      const room = MOST - (calm.length < here.length ? 1 : 0); // all errors together take the room of one
      for (const t of calm.slice(0, Math.max(0, calm.length - room))) this.close(t.id);
    }
    this.#run();
  }

  /** The dialog that is in front, or the corner. */
  get #front(): Place { return this.#dialogs.at(-1) ?? null; }
  /** Whether somebody can see it and reach it: not what lies behind a dialog, nor what waits behind another message. */
  #isShown(toast: Toast): boolean {
    const { calm, error } = this.standing(toast.place);
    return toast.place === this.#front && (toast === error || calm.includes(toast));
  }
  /** Time runs only for what can be read: not while somebody reads, and not for what is not shown. */
  #run(): void {
    for (const t of this.list) {
      if (t.kind === 'error' || this.#held.has(t.place) || !this.#isShown(t)) this.#stop(t.id);
      else if (!this.#timers.has(t.id)) this.#timers.set(t.id, setTimeout(() => this.close(t.id), STAYS_MS));
    }
  }
  #stop(id: number): void {
    clearTimeout(this.#timers.get(id));
    this.#timers.delete(id);
  }
}
export const toasts = new Toasts();
