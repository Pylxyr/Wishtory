import { tick } from 'svelte';
import { asError } from '../backend/client';
import type { ApiError } from '../backend/types.gen';
import { session } from './session.svelte';

/**
 * One answer. `era` tells whether what it was about has changed since it was asked for. `visit` is when it was asked: a
 * failure is told on the page that wanted the answer, and asked about again when somebody comes back.
 */
interface Entry { value: unknown; error: ApiError | null; era: number; visit: number }

/** What could not be had, and whether older figures stand in its place. */
export interface Trouble { error: ApiError; outdated: boolean }

/** Answers of the backend under a key, asked for when they are first read. */
export class Answers {
  #entries = $state.raw<ReadonlyMap<string, Entry>>(new Map());
  #era = $state(0);
  /** Why the last answer of all did not come, or null when it did. */
  #last = $state.raw<ApiError | null>(null);
  #asking = new Map<string, { era: number; done: Promise<void> }>();

  /** The answer, or null until it is there. Reading it asks for it once, however many places read the same key. */
  read<T>(key: string, ask: () => Promise<T>): T | null {
    const entry = this.#entries.get(key);
    if (entry?.era !== this.#era || (entry.error && entry.visit !== session.visit)) void this.#ask(key, ask);
    return (entry?.value as T | undefined) ?? null;
  }

  /** Asks for an answer before anybody reads it, so that it is there when somebody does. Resolves once it has come or failed. */
  ahead<T>(key: string, ask: () => Promise<T>): Promise<void> {
    return this.#entries.get(key)?.era === this.#era ? Promise.resolve() : this.#ask(key, ask);
  }

  /** What this page asked for under these keys and did not get. */
  trouble(mine: (key: string) => boolean): Trouble | null {
    const failed = [...this.#entries].filter(([key, entry]) => entry.error && entry.visit === session.visit && mine(key)).map(([, entry]) => entry);
    return failed.length ? { error: failed[0].error!, outdated: failed.some((entry) => entry.value !== undefined) } : null;
  }

  /**
   * Why there is no answer under a key, on whichever page. That stands until there is one, also while it is asked for again.
   * For one that was not asked for since things changed, what the last answer said stands meanwhile: it is likely to end the same.
   */
  missing(key: string): ApiError | null {
    const entry = this.#entries.get(key);
    return entry && (entry.error || entry.era === this.#era) ? entry.error : this.#last;
  }

  /**
   * Asks again for everything on screen, and for the rest when it is read. Old answers stay until the new ones arrive;
   * those `keep` does not want are dropped at once. Answers false when things changed again meanwhile.
   */
  async renew(keep: (key: string) => boolean = () => true): Promise<boolean> {
    this.#entries = new Map([...this.#entries].filter(([key]) => keep(key)));
    const era = ++this.#era;
    await tick(); // everything on screen reads its answers again now, which asks for them
    await Promise.all([...this.#asking.values()].map((asking) => asking.done));
    if (era !== this.#era) return false;
    // Nobody reads these any more, so nobody asked about them again. They are asked about when they are read.
    const over = ([, entry]: [string, Entry]) => entry.error && entry.era !== era;
    if ([...this.#entries].some(over)) this.#entries = new Map([...this.#entries].filter((e) => !over(e)));
    return true;
  }

  /** Asks once per era. Changes nothing before the answer is there. */
  #ask(key: string, ask: () => Promise<unknown>): Promise<void> {
    const era = this.#era, visit = session.visit;
    const running = this.#asking.get(key);
    if (running?.era === era) return running.done;
    const done = this.#fetch(key, era, visit, ask);
    this.#asking.set(key, { era, done });
    return done;
  }

  async #fetch(key: string, era: number, visit: number, ask: () => Promise<unknown>): Promise<void> {
    let value: unknown, error: ApiError | null = null;
    try { value = await ask(); } catch (e) { error = asError(e); }
    if (this.#asking.get(key)?.era === era) this.#asking.delete(key);
    if (era !== this.#era) return; // changed meanwhile; whoever needs this has asked again
    this.#last = error;
    const before = this.#entries.get(key)?.value;
    this.#entries = new Map(this.#entries).set(key, { value: error ? before : value, error, era, visit });
  }
}
