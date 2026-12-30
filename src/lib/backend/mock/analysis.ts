// Works out everything the Rust side answers about an account from its pulls, by the meanings written in the contract.
import type * as T from '../types.gen';
import { itemKind, pools, shortPoolLabel, type PoolRules } from './game-data';
import type { MockPull } from './pulls';

const mean = (list: readonly number[]) => (list.length ? list.reduce((a, b) => a + b, 0) / list.length : null);

/** A part of a pool in which no pull is missing and whose first pull starts a run: what luck can be measured on. */
interface Whole { pulls: number; fives: number }

/** One pool, walked from its oldest pull to its newest. */
interface Walk {
  rules: PoolRules; total: number;
  /** When its last pull was made; "" before the first one. */
  until: string;
  fives: T.FiveStar[]; fours: T.FourStar[];
  sinceFive: number; sinceFour: number; currentFours: number[];
  /** The counters may be higher than they read. */
  atLeast: boolean; fourAtLeast: boolean;
  /** Pulls are missing somewhere in the pool. */
  incomplete: boolean;
  /** Between which saved pulls they are missing for certain. */
  holes: { from: string; to: string }[];
  /** The first saved pull may not have been the first one made. */
  startsLate: boolean;
  /** Whether the next 5★ is guaranteed; null when nobody can know. */
  owed: boolean | null;
  /** The decided 5★ in their order, without the lost ones of which nobody knows whether they were owed: those are only counted. */
  record: T.PullOutcome[]; leftOut: number;
  whole: Whole | null; longest: Whole;
}

/** Everything about one account, worked out once for as long as its pulls stay the same. */
export class Analysis {
  #walks: Walk[];
  /** The times between two saved pulls in which some may be missing. */
  #between: readonly T.Gap[];
  /** What each 4★ or 5★ was, by its place in the history. */
  #landed: (T.FiveStar | T.FourStar | null)[];
  #history: T.HistoryTable | null = null;
  #insights: T.Insights | null = null;

  /**
   * Every pool that is open now has a counter, pulled on or not, and so has one that is over but holds pulls. With a gap
   * before them the first run began before the saved pulls, so its length and what is owed after it are not known, and behind
   * one between them every counter begins again, unless the person says that nothing is missing there.
   */
  constructor(private game: T.GameId, private pulls: readonly MockPull[], openNow: (pool: T.PoolKey) => boolean, private gaps: readonly T.Gap[]) {
    const open = gaps.filter((gap) => gap.missing !== 'nothing'), fromStart = open.every((gap) => gap.from !== null);
    this.#between = open.filter((gap) => gap.from !== null);
    const isWhole = !this.#between.length && !pulls.some((p) => p.afterGap);
    const pulledOn = new Set(pulls.map((p) => p.pool));
    this.#walks = pools[game].map((rules) => {
      const known = fromStart && pulls.length > 0 && (pulledOn.has(rules.key) || isWhole);
      return {
        rules, total: 0, until: '', fives: [], fours: [], sinceFive: 0, sinceFour: 0, currentFours: [], atLeast: !known, fourAtLeast: !known, incomplete: false, holes: [], startsLate: !known,
        owed: known && rules.odds != null ? false : null, record: [], leftOut: 0, whole: known ? { pulls: 0, fives: 0 } : null, longest: { pulls: 0, fives: 0 }
      };
    });
    const walkOf = new Map(this.#walks.map((w) => [w.rules.key, w]));
    this.#landed = pulls.map((p) => this.#count(walkOf.get(p.pool)!, p));
    for (const w of this.#walks) if (w.total && this.#crossesAGap(w, null)) this.#breakOff(w);
    this.#walks = this.#walks.filter((w) => w.total > 0 || openNow(w.rules.key));
  }

  /** Whether pulls may be missing between the last one of a pool and the next one, or the end of the history. */
  #crossesAGap(w: Walk, next: string | null): boolean {
    return this.#between.some(({ to }) => w.until < to && (next === null || to < next));
  }

  /** A 5★ may be among the missing pulls: the counters begin again and count what is proven. */
  #breakOff(w: Walk): void {
    Object.assign(w, { longest: longer(w.whole, w.longest), whole: null, sinceFive: 0, sinceFour: 0, currentFours: [], owed: null, incomplete: true, atLeast: true, fourAtLeast: true });
  }

  #count(w: Walk, { item, lost, time, afterGap }: MockPull): T.FiveStar | T.FourStar | null {
    if (afterGap) w.holes.push({ from: w.until, to: time });
    if (afterGap || this.#crossesAGap(w, time)) this.#breakOff(w);
    w.until = time;
    w.total++; w.sinceFive++; w.sinceFour++;
    if (w.whole) w.whole.pulls++;
    const { id: item_id, name, rarity } = item;
    if (rarity === 5) {
      const outcome = lost == null ? null : lost ? 'loss' : w.owed == null ? null : w.owed ? 'guaranteed' : 'win';
      const star: T.FiveStar = { item_id, name, pity: w.sinceFive, at_least: w.atLeast, time, outcome };
      w.fives.push(star);
      if (outcome === 'loss' && w.owed === null) w.leftOut++; else if (outcome) w.record.push(outcome);
      if (w.rules.odds != null) w.owed = lost;
      // The first 5★ after an unknown start only says that the counter is empty now.
      if (w.whole) w.whole.fives++; else w.whole = { pulls: 0, fives: 0 };
      Object.assign(w, { sinceFive: 0, currentFours: [], atLeast: false });
      return star;
    }
    if (rarity !== 4) return null;
    const star: T.FourStar = { item_id, name, pity: w.sinceFour, at_least: w.fourAtLeast, time, is_character: item.kind === 'character' };
    w.fours.push(star);
    w.currentFours.push(w.sinceFive);
    Object.assign(w, { sinceFour: 0, fourAtLeast: false });
    return star;
  }

  #average(stars: readonly { pity: number; at_least: boolean }[]) { return mean(stars.filter((s) => !s.at_least).map((s) => s.pity)); }
  /** The average of the whole runs, or as long as there is none, how long the open one will be by its chances. */
  #averageFive({ fives, sinceFive, atLeast, rules }: Walk): Pick<T.PoolPity, 'avg_five_pity' | 'avg_five_runs'> {
    const outlook = atLeast || !sinceFive ? null : sinceFive + landing(rules.rates, sinceFive).reduce((all, chance, i) => all + chance * (i + 1), 0);
    return { avg_five_pity: this.#average(fives) ?? outlook, avg_five_runs: fives.filter((f) => !f.at_least).length };
  }

  pity(): T.PoolPity[] {
    return this.#walks.map((w) => ({
      pool: w.rules.key, label: w.rules.label, pity: w.sinceFive, at_least: w.atLeast, hard_pity: w.rules.hard, soft_pity: w.rules.soft,
      four_pity: w.sinceFour, four_at_least: w.fourAtLeast, current_fours: w.currentFours, rates: w.rules.rates,
      guaranteed: w.owed, featured_odds: w.rules.odds,
      total: w.total, five_stars: w.fives.length, four_stars: w.fours.length,
      ...this.#averageFive(w), avg_four_pity: this.#average(w.fours), incomplete: w.incomplete, complete_to: this.pulls.at(-1)?.time ?? null, gaps: [...this.gaps],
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
    const table: T.HistoryTable = { items: [], banners: [], id: [], time: [], item: [], banner: [], pity: [], pity_at_least: [], outcome: [], maybe_twice: [], holes: [], starts_late: [] };
    const place = new Map<string, number>();
    /** The index of a distinct item or banner, added to its list the first time it is met. */
    const indexIn = <V,>(list: V[], key: string, make: () => V) => {
      let at = place.get(key);
      if (at === undefined) { at = list.push(make()) - 1; place.set(key, at); }
      return at;
    };
    for (let i = this.pulls.length - 1; i >= 0; i--) {
      const { id, time, pool, item, banner } = this.pulls[i], star = this.#landed[i];
      if (star?.at_least) table.pity_at_least.push(table.pity.length);
      table.id.push(id); table.time.push(time); table.pity.push(star?.pity ?? null); table.outcome.push(star && 'outcome' in star ? star.outcome : null);
      table.item.push(indexIn(table.items, `item|${item.id || item.name}`, () => ({ item_id: item.id, name: item.name, kind: itemKind(item), rank: item.rarity, rank_is_known: true })));
      table.banner.push(indexIn(table.banners, `banner|${pool}|${banner}`, () => ({ pool, pool_label: shortPoolLabel(this.game, pool), name: banner })));
    }
    for (const { rules: { key: pool }, total, holes, startsLate } of this.#walks) {
      if (startsLate && total) table.starts_late.push(pool);
      for (const { from, to } of holes) {
        // The mock's holes are all among saved pulls, which show them by themselves.
        const before = table.time.findLastIndex((time) => time >= to) + 1;
        table.holes.push({ pool, pool_label: shortPoolLabel(this.game, pool), from, to, before, rests_on_an_answer: false });
      }
    }
    table.holes.sort((a, b) => a.before - b.before);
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
      const key = item.id || item.name, have = owned.get(key);
      if (have) { have.count++; have.last = time; } else owned.set(key, { item_id: item.id, name: item.name, kind: itemKind(item), rank: item.rarity, count: 1, first: time, last: time });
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
    const whole = fives.filter((f) => !f.at_least).sort((a, b) => a.pity - b.pity);
    const measured = longer(w.whole, w.longest);
    for (const f of whole) histogram[f.pity - 1]++;
    return {
      pool: rules.key, label: rules.label, total, five_stars: fives.length, hard_pity: rules.hard, soft_pity: rules.soft, rates: rules.rates, histogram,
      ...this.#averageFive(w), expected_pity: 1 / rules.overall,
      luck: measured.pulls < 50 ? null : luck(rules, measured), featured: rules.odds == null ? null : featuredRecord(rules.odds, w),
      earliest: whole[0] ?? null, latest: whole.at(-1) ?? null
    };
  }

  plan(pool: T.PoolKey, copies: number): T.PullPlan {
    const w = this.#walks.find((x) => x.rules.key === pool);
    const rules = w?.rules ?? pools[this.game].find((r) => r.key === pool)!;
    const at_least = w?.atLeast ?? true, incomplete = at_least && !!w?.incomplete, guaranteed = w?.owed ?? null;
    const pity = w?.sinceFive ?? 0;
    // Two weapons are featured in Genshin, and the plan is for one of them, chosen on the Epitomized Path.
    const chosen = this.game === 'genshin' && pool === 'weapon' ? 0.5 : 1;
    const cdf = planCdf(rules, copies, pity, rules.odds == null ? 1 : (guaranteed ? 1 : rules.odds / 100) * chosen, rules.odds == null ? 1 : (rules.odds / 100) * chosen);
    return { pool, copies, most_copies: mostCopies(pool), pity, at_least, incomplete, guaranteed, cdf, featured: rules.odds != null };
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

const longer = (now: Whole | null, before: Whole): Whole => (now && now.pulls >= before.pulls ? { ...now } : before);

/** Only one 5★ is certain in the Departure Warp, and it ends with it. */
export const mostCopies = (pool: T.PoolKey): number => (pool === 'beginner' ? 1 : 7);

/** Near enough for a mock: the number of 5★ in many pulls is close to a normal distribution. The core counts it exactly. */
function luck(rules: PoolRules, { pulls, fives }: Whole): T.Luck {
  const run = landing(rules.rates, 0);
  const average = run.reduce((a, p, i) => a + p * (i + 1), 0);
  const variance = run.reduce((a, p, i) => a + p * (i + 1 - average) ** 2, 0);
  const expected = pulls / average;
  const z = (fives - expected) / Math.sqrt((pulls * variance) / average ** 3);
  return { percentile: Math.min(0.999, Math.max(0.001, 1 / (1 + Math.exp(-1.702 * z)))), expected_fives: expected, pulls, fives };
}

function featuredRecord(odds: number, { fives, record, leftOut }: Walk): T.FeaturedRecord {
  const tosses = fives.map((f) => f.outcome).filter((o): o is 'win' | 'loss' => o === 'win' || o === 'loss');
  const kind = tosses.at(-1);
  const other = kind ? tosses.findLastIndex((o) => o !== kind) : -1;
  const count = (outcome: T.PullOutcome) => record.filter((o) => o === outcome).length;
  return { odds, wins: count('win'), losses: count('loss'), guaranteed: count('guaranteed'), left_out: leftOut, streak: kind ? { kind, length: tosses.length - 1 - other } : null, record };
}

/**
 * The exact chance of having every copy within n pulls. A 5★ is the wanted one with the chance `first`, or `later` once a
 * copy is there; the one after a miss is certain to be.
 */
function planCdf(rules: PoolRules, copies: number, pity: number, first: number, later: number): number[] {
  const fresh = landing(rules.rates, 0);
  const after = (start: readonly number[], run: readonly number[]) => {
    const out = Array<number>(start.length + run.length).fill(0);
    start.forEach((a, i) => { if (a) run.forEach((b, j) => { out[i + j + 1] += a * b; }); });
    return out;
  };
  /** The chance of having the copies so far on exactly pull n. */
  let have = [1];
  for (let c = 0; c < copies; c++) {
    const landed = after(have, c ? fresh : landing(rules.rates, pity)), hit = c ? later : first;
    have = after(landed.map((p) => p * (1 - hit)), fresh).map((p, i) => p + (landed[i] ?? 0) * hit);
  }
  let sum = 0;
  const cdf = have.map((p) => (sum += p));
  const end = cdf.findIndex((p) => p > 1 - 1e-9);
  return end < 0 ? cdf : [...cdf.slice(0, end), 1];
}
