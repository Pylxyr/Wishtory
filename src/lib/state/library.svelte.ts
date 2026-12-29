import { asError, backend } from '../backend/client';
import type { Account, ApiError, HistoryTable, Insights, PoolKey, PoolPity, PoolStars, PullPlan } from '../backend/types.gen';
import { accounts } from './accounts.svelte';
import { Answers, type Trouble } from './answers.svelte';
import { accountKey, prefs } from './prefs.svelte';
import { session } from './session.svelte';

/**
 * What is saved about the open account. Reading a field asks for it the first time and answers null until it is there:
 *
 *     {#if library.pity} … {:else} <Skeleton /> {/if}
 *
 * Every answer is kept under the account it belongs to and looked up by the account that is open, so another account's
 * numbers cannot be shown, however late or out of order the answers arrive.
 */
class Library {
  #answers = new Answers();
  /** Why the list of accounts could not be read the last time, so that it is from before the last change. */
  accountsError = $state.raw<ApiError | null>(null);

  get accounts(): readonly Account[] { return accounts.list; }

  /** Every pool of the game, in the game's order. */
  pity = $derived(this.#read('pity', (a): Promise<PoolPity[]> => backend.getPity(a.game, a.uid)));
  /** The pool that is looked at in this game: the one last chosen, or the characters' where there is no such choice. */
  pool = $derived.by((): PoolPity | null => {
    const of = (key: PoolKey | undefined) => this.pity?.find((p) => p.pool === key);
    return of(prefs.poolOf[session.game]) ?? of('character') ?? null;
  });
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

  /** What this page asked for and did not get: whether older figures stand in its place, and why. */
  #trouble = $derived.by((): Trouble | null => {
    if (this.accountsError) return { error: this.accountsError, outdated: true };
    if (!session.account) return null;
    const mine = `${accountKey(session.account)}|`;
    return this.#answers.trouble((key) => key.startsWith(mine));
  });
  /** Why something this page shows could not be loaded, or null. The shell says so; `reload()` tries again. */
  error = $derived(this.#trouble?.error ?? null);
  /** Whether the page shows figures from before the last change, because the new ones could not be read. */
  outdated = $derived(this.#trouble?.outdated ?? false);

  /**
   * Loads the accounts and everything on screen again: after a refresh, an import, a delete, a restore or a catalog
   * update. The old figures stay until the new ones arrive, so nothing flickers and a dial can move from one to the other.
   * It does not reject: what could not be read is in `error`, and the shell says that the old figures are old.
   */
  async reload(): Promise<void> {
    let listError: ApiError | null = null;
    try { await accounts.load(); } catch (e) { listError = asError(e); }
    const saved = accounts.list.map((a) => `${accountKey(a)}|`);
    if (await this.#answers.renew((key) => saved.some((s) => key.startsWith(s)))) this.accountsError = listError;
  }

  /** Asks for the figures of an account before its page is drawn: a page that has them then does not rearrange itself. */
  ahead(account: Account): Promise<void> {
    return this.#answers.ahead(`${accountKey(account)}|pity`, () => backend.getPity(account.game, account.uid));
  }

  #read<T>(what: string, get: (account: Account) => Promise<T>): T | null {
    const account = session.account;
    if (!account) return null;
    return this.#answers.read(`${accountKey(account)}|${what}`, () => get(account));
  }
}
export const library = new Library();
