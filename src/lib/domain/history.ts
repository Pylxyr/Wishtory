import type { Gap as AccountGap, HistoryTable, PoolKey, PoolPity } from '../backend/types.gen';
import { fold } from './search';

/** What a row of the list is. A pull has its rank. */
export const ROW = { question: 0, gap: 1, start: 2, three: 3, four: 4, five: 5 } as const;

/**
 * Pulls of a pool are missing, and it shows right after (older than) the pull at `after`; -1 is above the newest one.
 * They were made between the saved pulls of the times `older` and `newer`, which is null when none has been saved since.
 */
export interface Gap { after: number; pool: PoolKey; label: string; older: string; newer: string | null }

/** What is worked out once for a history, so that a key in the search field only has to compare numbers. */
export interface HistoryIndex {
  table: HistoryTable;
  /** The days with pulls, newest first, like "2026-12-15", and which of them each pull was made on. */
  days: string[]; dayOf: Int32Array;
  /** Names as they are searched, by the numbers in `table.item` and `table.banner`. */
  itemNames: string[]; bannerNames: string[];
  /** Pulls whose pity says "at least". */
  minimum: ReadonlySet<number>;
  doubtful: ReadonlySet<number>;
  questions: { gap: AccountGap; after: number; pools: Set<PoolKey> }[];
  /** From the newest to the oldest. */
  gaps: Gap[];
  /** Pools whose first saved pull was not the first one made. */
  startsLate: ReadonlySet<PoolKey>;
  /** Pools with pulls and without a counter: the Beginners' Wish, and the Departure Warp once it is over. */
  uncounted: { pool: PoolKey; label: string; total: number }[];
}

export interface HistoryChoice {
  ranks: 'five' | 'four' | 'all';
  /** Only 5★ that were won or lost, without the guaranteed ones and those of pools where nothing is featured. */
  tossed: boolean;
  pool: PoolKey | null;
  query: string;
}

/** A month of the list: where it begins, how many pulls it had, and the 5★ among the rows that are shown. */
export interface Month { month: string; row: number; pulls: number; fives: number[] }

/** The list as it is drawn. Row `r` is a `kinds[r]` (see `ROW`) and `refs[r]` is the number of its pull or gap. */
export interface HistoryLayout {
  kinds: Uint8Array; refs: Int32Array;
  /** 1 for a row that begins a day. `dayRows` are those rows, and `dayRefs` the days they begin. */
  opens: Uint8Array; dayRows: number[]; dayRefs: number[];
  /** Pulls of each day in the chosen pool, those that are not listed too. */
  dayTotals: Int32Array;
  months: Month[];
  /** Pulls that are listed, pulls that would be with every rank, and all of the chosen pools. */
  shown: number; matching: number; saved: number;
  /** Includes possible repeats, to show them even when nothing else matches. */
  listed: number;
  summary: HistorySummary;
}

/** What the chosen pools and the search hold. The ranks that are listed change nothing about it: they hide pulls, and do not undo them. */
export interface HistorySummary {
  fives: number;
  /** The pulls they were found in; null when the search names items, because then the others are left out by name and not by luck. */
  pulls: number | null;
  /** How many pulls a 5★ took, from the `runs` that are known from their first pull to their last. */
  average: number | null; runs: number;
  won: number; decided: number;
}

/** A banner's name without who was on it, "Moment of Bloom (Hu Tao)": who looks for Hu Tao wants her, not everything else from there. */
export const bannerTitle = (name: string): string => name.replace(/ \([^()]*\)$/, '');

type Counter = Pick<PoolPity, 'pool' | 'pity' | 'at_least' | 'incomplete' | 'total'> & Partial<Pick<PoolPity, 'gaps'>>;

function questionsOf(table: HistoryTable, counters: readonly Counter[]): HistoryIndex['questions'] {
  const byTime = new Map<string, HistoryIndex['questions'][number]>();
  for (const { pool, gaps } of counters) {
    for (const gap of gaps ?? []) {
      const key = gap.from + '|' + gap.to, previous = byTime.get(key);
      if (previous) { previous.pools.add(pool); continue; }
      let lo = 0, hi = table.time.length;
      while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (table.time[mid] > gap.to) lo = mid + 1; else hi = mid;
      }
      byTime.set(key, { gap, after: lo - 1, pools: new Set([pool]) });
    }
  }
  return [...byTime.values()].sort((a, b) => b.gap.to.localeCompare(a.gap.to));
}

/** A ten-pull has the same second in every row. */
const TEN = 10;

/**
 * Where pulls are missing. The table does not say it, but a pity that is only a minimum was counted from that place, so it
 * lies as many pulls of the pool back. `counters` tell the same about the runs that are still open.
 *
 * A counter also begins again where nothing is missing: behind a pull whose rarity nobody knows, and at a ten-pull whose
 * order nobody knows. The table does not tell these from a hole, so where it can be one of them nothing is said.
 */
function findGaps(
  table: HistoryTable, counters: readonly Counter[], doubtful: ReadonlySet<number>
): Pick<HistoryIndex, 'gaps' | 'startsLate' | 'uncounted'> {
  const gaps = new Map<string, Gap>(), startsLate = new Set<PoolKey>();
  const { time, items, item } = table, poolOf = table.banners.map((b) => b.pool), counterOf = new Map(counters.map((c) => [c.pool, c]));
  /** The pulls of each pool, newest first, and the place of every pull among them. */
  const pulls = new Map<PoolKey, number[]>(), place = new Int32Array(item.length);
  for (let i = 0; i < place.length; i++) {
    const pool = poolOf[table.banner[i]];
    if (pool === null || doubtful.has(i)) continue;
    let list = pulls.get(pool);
    if (!list) pulls.set(pool, (list = []));
    place[i] = list.push(i) - 1;
  }
  const labelOf = (list: readonly number[]) => table.banners[table.banner[list[0]]].pool_label;
  const rankOf = (pull: number) => items[item[pull]].rank;
  const inItsSecond = (list: readonly number[], at: number) => {
    let first = at, last = at;
    while (first > 0 && time[list[first - 1]] === time[list[at]]) first--;
    while (last < list.length - 1 && time[list[last + 1]] === time[list[at]]) last++;
    return last - first + 1;
  };
  /** One answer holds for the whole account, so a pool without a counter goes by those of the others. */
  const asked = counters.flatMap((c) => c.gaps ?? []);

  /** The run of a pool whose oldest known pull is number `last` among them began in a gap, or before all of them. `ended` is the place of the star that ended it. */
  const begins = (pool: PoolKey, last: number, rank: number, ended?: number) => {
    const list = pulls.get(pool), counter = counterOf.get(pool);
    if (!list) return;
    // The core stops a counter both at a known hole and at an unanswered interval. Only the latter can take an answer.
    const older = last + 1, before = time[list[older]], since = time[list[last]];
    if ((counter ? counter.gaps : asked)?.some((gap) => gap.missing !== 'nothing' && (!before || gap.to > before) && (!since || gap.to < since))) return;
    if (!before) { startsLate.add(pool); return; }
    if (!counter?.incomplete || !items[item[list[older]]].rank_is_known) return;
    const around = [last, older].filter((at) => at >= 0).map((at) => inItsSecond(list, at));
    const inTen = Math.max(...around, ended === undefined ? 0 : inItsSecond(list, ended)) >= TEN;
    if (Math.max(...around) > TEN || (inTen && list.slice(older, older + TEN).some((pull) => rankOf(pull) === rank))) return;
    // A second with two to nine pulls lacks the others itself. Any other hole shows late, by a run that is too long or a 5★ lost
    // twice, and can lie anywhere since the last 5★ and the last 4★.
    let from = older;
    if (!around.some((n) => n > 1 && n < TEN)) {
      const seen = new Set<number>();
      while (seen.add(rankOf(list[from])) && !(seen.has(5) && seen.has(4)) && from < list.length - 1) from++;
    }
    const after = last < 0 ? list[0] - 1 : list[last];
    gaps.set(`${pool}|${after}`, { after, pool, label: labelOf(list), older: time[list[from]], newer: since ?? null });
  };
  for (const { pool, pity, at_least, total } of counters) if (at_least && total > 0) begins(pool, pity - 1, 5);
  for (const i of table.pity_at_least) {
    const pool = poolOf[table.banner[i]], pity = table.pity[i];
    if (pool !== null && pity !== null) begins(pool, place[i] + pity - 1, rankOf(i), place[i]);
  }
  const uncounted = [...pulls].filter(([pool]) => !counterOf.has(pool)).map(([pool, list]) => ({ pool, label: labelOf(list), total: list.length }));
  return { gaps: [...gaps.values()].sort((a, b) => a.after - b.after), startsLate, uncounted };
}

export function indexHistory(table: HistoryTable, counters: readonly Counter[] = []): HistoryIndex {
  const days: string[] = [], dayOf = new Int32Array(table.time.length);
  for (let i = 0; i < dayOf.length; i++) {
    const time = table.time[i];
    if (!days.length || !time.startsWith(days[days.length - 1])) days.push(time.slice(0, 10));
    dayOf[i] = days.length - 1;
  }
  const doubtful = new Set(table.maybe_twice);
  return {
    table, days, dayOf, itemNames: table.items.map((i) => fold(i.name)), bannerNames: table.banners.map((b) => fold(bannerTitle(b.name ?? ''))),
    minimum: new Set(table.pity_at_least), doubtful, questions: questionsOf(table, counters), ...findGaps(table, counters, doubtful)
  };
}

const LOWEST = { five: 5, four: 4, all: 3 } as const;

/** Narrows a history down and lays it out by day. Every word has to occur in the name of the item or of its banner. */
export function layOut(index: HistoryIndex, { ranks, tossed, pool, query }: HistoryChoice): HistoryLayout {
  const { table, days, dayOf, gaps } = index;
  const { item, banner, outcome } = table, count = item.length;
  // A bit for every word, so that each distinct name is read once and a pull costs one comparison.
  const words = [...new Set(fold(query).split(' ').filter(Boolean))], extra = words.splice(30), all = 2 ** words.length - 1;
  const found = (name: string) => words.reduce((bits, word, w) => (name.includes(word) ? bits | (1 << w) : bits), 0);
  const inItem = index.itemNames.map(found), inBanner = index.bannerNames.map(found);
  const rank = table.items.map((i) => i.rank), inPool = table.banners.map((b) => pool === null || b.pool === pool);
  const lowest = tossed ? 5 : LOWEST[ranks];
  // Between the results of a search a gap says nothing.
  const missing: { after: number; kind: number; ref: number }[] = [];
  if (!words.length && !tossed) {
    gaps.forEach((g, ref) => {
      if (!pool || pool === g.pool) missing.push({ after: g.after, kind: ROW.gap, ref });
    });
    const hasNoCounter = index.uncounted.some((p) => p.pool === pool);
    index.questions.forEach((q, ref) => {
      if (!pool || hasNoCounter || q.pools.has(pool)) missing.push({ after: q.after, kind: ROW.question, ref });
    });
    missing.sort((a, b) => a.after - b.after);
  }

  const most = count + missing.length + 1;
  const kinds = new Uint8Array(most), refs = new Int32Array(most), opens = new Uint8Array(most), dayTotals = new Int32Array(days.length);
  const dayRows: number[] = [], dayRefs: number[] = [], months: Month[] = [];
  let rows = 0, day = -1, gap = 0, shown = 0, matching = 0, saved = 0, listed = 0;
  let fives = 0, sum = 0, runs = 0, won = 0, decided = 0, byName = false;
  const add = (kind: number, ref: number) => { kinds[rows] = kind; refs[rows] = ref; rows++; };
  const until = (i: number) => {
    while (gap < missing.length && missing[gap].after < i) {
      const place = missing[gap++];
      add(place.kind, place.ref);
    }
  };
  let repeat = 0;
  for (let i = 0; i < count; i++) {
    const doubtful = table.maybe_twice[repeat] === i;
    if (doubtful) repeat++;
    if (!inPool[banner[i]]) continue;
    if (!doubtful) { dayTotals[dayOf[i]]++; saved++; }
    if ((inItem[item[i]] | inBanner[banner[i]]) !== all) continue;
    if (extra.length && !extra.every((word) => index.itemNames[item[i]].includes(word) || index.bannerNames[banner[i]].includes(word))) continue;
    if (!doubtful) {
      matching++;
      if (inBanner[banner[i]] !== all) byName = true;
      if (rank[item[i]] === 5) {
        const pity = table.pity[i], result = outcome[i];
        fives++;
        if (pity !== null && !index.minimum.has(i)) { sum += pity; runs++; }
        if (result === 'win') won++;
        if (result === 'win' || result === 'loss') decided++;
      }
    }
    if (rank[item[i]] < lowest || (tossed && outcome[i] !== 'win' && outcome[i] !== 'loss')) continue;
    until(i);
    if (dayOf[i] !== day) {
      day = dayOf[i];
      const month = days[day].slice(0, 7);
      if (months[months.length - 1]?.month !== month) months.push({ month, row: rows, pulls: 0, fives: [] });
      opens[rows] = 1;
      dayRows.push(rows);
      dayRefs.push(day);
    }
    if (!doubtful && rank[item[i]] === 5) months[months.length - 1].fives.push(i);
    add(rank[item[i]], i);
    listed++;
    if (!doubtful) shown++;
  }
  if (listed) {
    until(count);
    const late = pool === null ? index.startsLate.size > 0 : index.startsLate.has(pool);
    if (late && !words.length && !tossed) add(ROW.start, 0);
  }
  const byMonth = new Map(months.map((m) => [m.month, m]));
  days.forEach((d, at) => { const m = byMonth.get(d.slice(0, 7)); if (m) m.pulls += dayTotals[at]; });
  const summary: HistorySummary = { fives, pulls: byName ? null : matching, average: runs ? sum / runs : null, runs, won, decided };
  return { kinds: kinds.subarray(0, rows), refs: refs.subarray(0, rows), opens, dayRows, dayRefs, dayTotals,
    months, shown, matching, saved, listed, summary };
}
