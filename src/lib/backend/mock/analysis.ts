// Works out everything the Rust side answers about an account from its pulls, by the meanings written in the contract.
import type * as T from '../types.gen';
import { itemKind, pools, shortPoolLabel, type PoolRules } from './game-data';
import type { MockPull } from './pulls';

const mean = (list: readonly number[]) => (list.length ? list.reduce((a, b) => a + b, 0) / list.length : null);

/** One pool, walked from its oldest pull to its newest. */
interface Walk {
  rules: PoolRules; total: number;
  fives: T.FiveStar[]; fours: T.FourStar[];
  sinceFive: number; sinceFour: number; currentFours: number[];
  incomplete: boolean; owed: boolean | null;
}

/** Everything about one account, worked out once for as long as its pulls stay the same. */
export class Analysis {
  #walks: Walk[];
  /** Pity at which each 4★ or 5★ landed, by its place in the history. */
  #pity: (number | null)[];
  #history: T.HistoryTable | null = null;
  #insights: T.Insights | null = null;

  /**
   * Every pool that is open now has a counter, pulled on or not, and so has one that is over but holds pulls. Without
   * `fromStart` the first run began before the saved pulls, so its length and what is owed after it are not known.
   */
  constructor(private game: T.GameId, private pulls: readonly MockPull[], openNow: (pool: T.PoolKey) => boolean, private fromStart: boolean) {
    this.#walks = pools[game].map((rules) => ({
      rules, total: 0, fives: [], fours: [], sinceFive: 0, sinceFour: 0, currentFours: [], incomplete: false, owed: fromStart ? false : null
    }));
    const walkOf = new Map(this.#walks.map((w) => [w.rules.key, w]));
    this.#pity = pulls.map((p) => {
      const w = walkOf.get(p.pool)!;
      const { id: item_id, name, rarity } = p.item;
      w.total++; w.sinceFive++; w.sinceFour++;
      if (w.sinceFive > w.rules.hard) w.incomplete = true;
      if (rarity === 5) {
        const pity = w.sinceFive;
        w.fives.push({ item_id, name, pity, time: p.time, outcome: p.outcome });
        if (p.outcome || w.owed === null) w.owed = p.outcome === 'loss';
        w.sinceFive = 0; w.currentFours = [];
        return pity;
      }
      if (rarity !== 4) return null;
      const pity = w.sinceFour;
      w.fours.push({ item_id, name, pity, time: p.time, is_character: p.item.kind === 'character' });
      w.currentFours.push(w.sinceFive);
      w.sinceFour = 0;
      return pity;
    });
    this.#walks = this.#walks.filter((w) => w.total > 0 || openNow(w.rules.key));
  }

  /** The 5★ whose run is saved from its first pull to its last. A run longer than hard pity has pulls missing. */
  #whole(w: Walk) { return w.fives.filter((f, i) => f.pity <= w.rules.hard && (this.fromStart || i > 0)); }
  #average(w: Walk) { return mean(this.#whole(w).map((f) => f.pity)); }

  pity(): T.PoolPity[] {
    return this.#walks.map((w) => ({
      pool: w.rules.key, label: w.rules.label, pity: w.sinceFive, hard_pity: w.rules.hard, soft_pity: w.rules.soft,
      four_pity: w.sinceFour, current_fours: w.currentFours, rates: w.rules.rates,
      guaranteed: w.rules.odds == null ? null : w.total ? w.owed : false, featured_odds: w.rules.odds,
      total: w.total, five_stars: w.fives.length, four_stars: w.fours.length,
      avg_five_pity: this.#average(w), avg_four_pity: mean(w.fours.map((f) => f.pity)), incomplete: w.incomplete,
      recent_fives: w.fives.slice(-50).reverse(), recent_fours: w.fours.slice(-20).reverse()
    }));
  }

  stars(pool: T.PoolKey, rank: 4 | 5): T.PoolStars {
    const w = this.#walks.find((x) => x.rules.key === pool);
    return { fives: rank === 5 ? w?.fives ?? [] : [], fours: rank === 4 ? w?.fours ?? [] : [] };
  }

  history(): T.HistoryTable {
    return (this.#history ??= this.#buildHistory());
  }
  #buildHistory(): T.HistoryTable {
    const table: T.HistoryTable = { items: [], banners: [], id: [], time: [], item: [], banner: [], pity: [], outcome: [] };
    const place = new Map<string, number>();
    /** The index of a distinct item or banner, added to its list the first time it is met. */
    const indexIn = <V,>(list: V[], key: string, make: () => V) => {
      let at = place.get(key);
      if (at === undefined) { at = list.push(make()) - 1; place.set(key, at); }
      return at;
    };
    for (let i = this.pulls.length - 1; i >= 0; i--) {
      const { id, time, pool, item, banner, outcome } = this.pulls[i];
      table.id.push(id); table.time.push(time); table.pity.push(this.#pity[i]); table.outcome.push(outcome);
      table.item.push(indexIn(table.items, `item|${item.id}`, () => ({ item_id: item.id, name: item.name, kind: itemKind(item), rank: item.rarity })));
      table.banner.push(indexIn(table.banners, `banner|${pool}|${banner}`, () => ({ pool, pool_label: shortPoolLabel(this.game, pool), name: banner })));
    }
    return table;
  }

  insights(): T.Insights {
    return (this.#insights ??= this.#buildInsights());
  }
  #buildInsights(): T.Insights {
    const { pulls } = this;
    const months = new Map<string, T.MonthCount>(), days = new Map<string, number>(), owned = new Map<string, T.OwnedItem>();
    for (const month of monthsBetween(pulls[0]?.time, pulls.at(-1)?.time)) months.set(month, { month, pulls: 0, five_stars: 0, four_stars: 0 });
    for (const { time, item } of pulls) {
      const month = months.get(time.slice(0, 7))!, day = time.slice(0, 10);
      month.pulls++;
      days.set(day, (days.get(day) ?? 0) + 1);
      if (item.rarity < 4) continue;
      if (item.rarity === 5) month.five_stars++; else month.four_stars++;
      const have = owned.get(item.id);
      if (have) { have.count++; have.last = time; } else owned.set(item.id, { item_id: item.id, name: item.name, kind: itemKind(item), rank: item.rarity, count: 1, first: time, last: time });
    }
    const [day, most] = [...days].reduce((a, b) => (b[1] > a[1] ? b : a), ['', 0]);
    const sum = (key: 'five_stars' | 'four_stars') => [...months.values()].reduce((n, m) => n + m[key], 0);
    return {
      total: pulls.length, five_stars: sum('five_stars'), four_stars: sum('four_stars'), first: pulls[0]?.time ?? null, last: pulls.at(-1)?.time ?? null,
      busiest_day: most ? { day, pulls: most } : null, pools: this.#walks.map((w) => this.#poolInsight(w)), months: [...months.values()],
      collection: [...owned.values()].sort((a, b) => b.rank - a.rank || b.count - a.count || a.name.localeCompare(b.name))
    };
  }

  #poolInsight(w: Walk): T.PoolInsight {
    const { rules, fives, total } = w;
    const histogram = Array<number>(rules.hard).fill(0);
    const whole = this.#whole(w).sort((a, b) => a.pity - b.pity);
    for (const f of whole) histogram[f.pity - 1]++;
    return {
      pool: rules.key, label: rules.label, total, five_stars: fives.length, hard_pity: rules.hard, soft_pity: rules.soft, rates: rules.rates, histogram,
      avg_five_pity: this.#average(w), expected_pity: 1 / rules.overall,
      luck: total < 50 || w.incomplete ? null : luck(rules, total, fives.length), featured: rules.odds == null ? null : featuredRecord(rules.odds, fives),
      earliest: whole[0] ?? null, latest: whole.at(-1) ?? null
    };
  }

  plan(pool: T.PoolKey, copies: number): T.PullPlan {
    const w = this.#walks.find((x) => x.rules.key === pool);
    const rules = w?.rules ?? pools[this.game].find((r) => r.key === pool)!;
    const pity = Math.min(w?.sinceFive ?? 0, rules.hard - 1), guaranteed = w?.owed ?? false;
    return { pool, copies, pity, guaranteed, cdf: planCdf(rules, copies, pity, guaranteed), featured: rules.odds != null };
  }
}

function* monthsBetween(first: string | undefined, last: string | undefined): Generator<string> {
  if (!first || !last) return;
  let [year, month] = first.split('-').map(Number);
  for (;;) {
    const name = `${year}-${String(month).padStart(2, '0')}`;
    if (name > last.slice(0, 7)) return;
    yield name;
    if (++month > 12) { month = 1; year++; }
  }
}

/** The chance that a run of pulls from pity `from` ends on its 1st, 2nd, … pull. */
function landing(rates: readonly number[], from: number): number[] {
  let still = 1;
  return rates.slice(from).map((r) => { const here = still * r; still *= 1 - r; return here; });
}

/** Near enough for a mock: the number of 5★ in many pulls is close to a normal distribution. The core counts it exactly. */
function luck(rules: PoolRules, total: number, fives: number): T.Luck {
  const run = landing(rules.rates, 0);
  const average = run.reduce((a, p, i) => a + p * (i + 1), 0);
  const variance = run.reduce((a, p, i) => a + p * (i + 1 - average) ** 2, 0);
  const expected = total / average;
  const z = (fives - expected) / Math.sqrt((total * variance) / average ** 3);
  return { percentile: Math.min(0.999, Math.max(0.001, 1 / (1 + Math.exp(-1.702 * z)))), expected_fives: expected };
}

function featuredRecord(odds: number, fives: readonly T.FiveStar[]): T.FeaturedRecord {
  const record = fives.map((f) => f.outcome).filter((o) => o !== null);
  const tosses = record.filter((o): o is 'win' | 'loss' => o !== 'guaranteed');
  const kind = tosses.at(-1);
  const other = kind ? tosses.findLastIndex((o) => o !== kind) : -1;
  const count = (outcome: T.PullOutcome) => record.filter((o) => o === outcome).length;
  return { odds, wins: count('win'), losses: count('loss'), guaranteed: count('guaranteed'), streak: kind ? { kind, length: tosses.length - 1 - other } : null, record };
}

/** The exact chance of having every copy within n pulls. */
function planCdf(rules: PoolRules, copies: number, pity: number, guaranteed: boolean): number[] {
  const win = rules.odds == null ? 1 : rules.odds / 100;
  const fresh = landing(rules.rates, 0);
  const after = (start: readonly number[], run: readonly number[]) => {
    const out = Array<number>(start.length + run.length).fill(0);
    start.forEach((a, i) => { if (a) run.forEach((b, j) => { out[i + j + 1] += a * b; }); });
    return out;
  };
  // `free` and `owed`: chances of standing right after a 5★ on pull n, without and with the next one guaranteed.
  let free = [guaranteed ? 0 : 1], owed = [guaranteed ? 1 : 0];
  let run = landing(rules.rates, pity);
  for (let c = 0; c < copies; c++) {
    const landed = after(free, run), sure = after(owed, run);
    const second = after(landed.map((p) => p * (1 - win)), fresh);
    free = second.map((p, i) => p + (landed[i] ?? 0) * win + (sure[i] ?? 0));
    owed = [0];
    run = fresh;
  }
  let sum = 0;
  const cdf = free.map((p) => (sum += p));
  const end = cdf.findIndex((p) => p > 1 - 1e-9);
  return end < 0 ? cdf : [...cdf.slice(0, end), 1];
}
