import { tick } from 'svelte';
import { asError, backend } from '../backend/client';
import type { Account, ApiError, HistoryTable, Insights, PoolKey, PoolPity, PoolStars, PullPlan } from '../backend/types.gen';
import { accounts } from './accounts.svelte';
import { accountKey } from './prefs.svelte';
import { session } from './session.svelte';

/** One answer about one account. `era` tells whether the saved history has changed since it was asked for. */
interface Entry { value: unknown; error: ApiError | null; era: number }

/**
 * What is saved about the open account. Reading a field asks for it the first time and answers null until it is there:
 *
 *     {#if library.pity} … {:else if library.error} … {:else} <Skeleton /> {/if}
 *
 * Every answer is kept under the account it belongs to and looked up by the account that is open, so another account's
 * numbers cannot be shown, however late or out of order the answers arrive.
 */
class Library {
  #entries = $state.raw<ReadonlyMap<string, Entry>>(new Map());
  #era = $state(0);
  #asking = new Map<string, { era: number; done: Promise<void> }>();

  get accounts(): readonly Account[] { return accounts.list; }

  /** Every pool of the game, in the game's order. */
  pity = $derived(this.#read('pity', (a): Promise<PoolPity[]> => backend.getPity(a.game, a.uid)));
  /** Every pull, as columns, newest first. Up to 50,000 rows: filter it in one `$derived` and show it in a `VirtualList`. */
  history = $derived(this.#read('history', (a): Promise<HistoryTable> => backend.getHistory(a.game, a.uid)));
  insights = $derived(this.#read('insights', (a): Promise<Insights> => backend.getInsights(a.game, a.uid)));

  /** Every 5★ or 4★ of one pool, oldest first. */
  poolStars(pool: PoolKey, rank: 4 | 5): PoolStars | null {
    return this.#read(`stars|${pool}|${rank}`, (a) => backend.getPoolStars(a.game, a.uid, pool, rank));
  }
  /** The chance of getting 1 to 7 copies within n pulls. */
  plan(pool: PoolKey, copies: number): PullPlan | null {
    return this.#read(`plan|${pool}|${copies}`, (a) => backend.planPulls(a.game, a.uid, pool, copies));
  }

  /** Why something about the open account could not be loaded, or null. `reload()` tries again. */
  error = $derived.by((): ApiError | null => {
    if (!session.account) return null;
    const mine = `${accountKey(session.account)}|`;
    for (const [key, entry] of this.#entries) if (entry.error && key.startsWith(mine)) return entry.error;
    return null;
  });

  /**
   * Loads the accounts and everything on screen again: after a refresh, an import, a delete, a restore or a catalog
   * update. The old figures stay until the new ones arrive, so nothing flickers and a dial can move from one to the other.
   */
  async reload(): Promise<void> {
    await accounts.load();
    const saved = accounts.list.map((a) => `${accountKey(a)}|`);
    this.#entries = new Map([...this.#entries].filter(([key]) => saved.some((s) => key.startsWith(s))));
    this.#era++;
    await tick(); // everything on screen reads its fields again now, which asks for them; the rest waits until it is read
    await Promise.all([...this.#asking.values()].map((asking) => asking.done));
  }

  #read<T>(what: string, get: (account: Account) => Promise<T>): T | null {
    const account = session.account;
    if (!account) return null;
    const key = `${accountKey(account)}|${what}`;
    const entry = this.#entries.get(key);
    if (entry?.era !== this.#era) void this.#ask(key, () => get(account));
    return (entry?.value as T | undefined) ?? null;
  }

  /** Asks once per era, however many places read the same field. Changes nothing before the answer is there. */
  #ask(key: string, ask: () => Promise<unknown>): Promise<void> {
    const era = this.#era;
    const running = this.#asking.get(key);
    if (running?.era === era) return running.done;
    const done = this.#fetch(key, era, ask);
    this.#asking.set(key, { era, done });
    return done;
  }

  async #fetch(key: string, era: number, ask: () => Promise<unknown>): Promise<void> {
    let value: unknown, error: ApiError | null = null;
    try { value = await ask(); } catch (e) { error = asError(e); }
    if (this.#asking.get(key)?.era === era) this.#asking.delete(key);
    if (era !== this.#era) return; // the history changed meanwhile; whoever needs this has asked again
    const before = this.#entries.get(key)?.value;
    this.#entries = new Map(this.#entries).set(key, { value: error ? before : value, error, era });
  }
}
export const library = new Library();
