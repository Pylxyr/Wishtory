import type { Gap, HistoryTable, PoolKey, PoolPity } from '../backend/types.gen';
import { fold } from './search';

/** What a row of the list is. A pull has its rank. */
export const ROW = { question: 0, hole: 1, start: 2, three: 3, four: 4, five: 5 } as const;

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
  /** The times that only the person can speak about, newest first. `before` means the same as in `table.holes`. */
  questions: { gap: Gap; before: number; pools: Set<PoolKey> }[];
  /** Pools whose first saved pull may not have been the first one made, unless a question says so already. */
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

/** The list as it is drawn. Row `r` is a `kinds[r]` (see `ROW`) and `refs[r]` is the number of its pull, hole or question. */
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

type Counter = Pick<PoolPity, 'pool' | 'gaps'>;

function questionsOf(table: HistoryTable, counters: readonly Counter[]): HistoryIndex['questions'] {
  const byTime = new Map<string, HistoryIndex['questions'][number]>();
  for (const { pool, gaps } of counters) {
    for (const gap of gaps) {
      const key = gap.from + '|' + gap.to, previous = byTime.get(key);
      if (previous) { previous.pools.add(pool); continue; }
      let lo = 0, hi = table.time.length;
      while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (table.time[mid] > gap.to) lo = mid + 1; else hi = mid;
      }
      byTime.set(key, { gap, before: lo, pools: new Set([pool]) });
    }
  }
  return [...byTime.values()].sort((a, b) => b.gap.to.localeCompare(a.gap.to));
}

function poolsOf(
  { banners, banner, starts_late }: HistoryTable, counters: readonly Counter[], doubtful: ReadonlySet<number>, questions: HistoryIndex['questions']
): Pick<HistoryIndex, 'startsLate' | 'uncounted'> {
  const counted = new Set(counters.map((c) => c.pool));
  const pulled = new Map<PoolKey, { label: string; total: number; oldest: number }>();
  for (let i = 0; i < banner.length; i++) {
    const { pool, pool_label } = banners[banner[i]];
    if (pool === null || doubtful.has(i)) continue;
    const have = pulled.get(pool);
    if (have) { have.total++; have.oldest = i; } else pulled.set(pool, { label: pool_label, total: 1, oldest: i });
  }
  /** One answer holds for the whole account, so a pool without a counter goes by the questions of the others. */
  const isAsked = (pool: PoolKey) => {
    const oldest = pulled.get(pool)?.oldest ?? -1;
    return questions.some(({ gap, before, pools }) => gap.missing !== 'nothing' && before > oldest && (pools.has(pool) || !counted.has(pool)));
  };
  return {
    startsLate: new Set(starts_late.filter((pool) => !isAsked(pool))),
    uncounted: [...pulled].filter(([pool]) => !counted.has(pool)).map(([pool, { label, total }]) => ({ pool, label, total }))
  };
}

export function indexHistory(table: HistoryTable, counters: readonly Counter[] = []): HistoryIndex {
  const days: string[] = [], dayOf = new Int32Array(table.time.length);
  for (let i = 0; i < dayOf.length; i++) {
    const time = table.time[i];
    if (!days.length || !time.startsWith(days[days.length - 1])) days.push(time.slice(0, 10));
    dayOf[i] = days.length - 1;
  }
  const doubtful = new Set(table.maybe_twice), questions = questionsOf(table, counters);
  return {
    table, days, dayOf, itemNames: table.items.map((i) => fold(i.name)), bannerNames: table.banners.map((b) => fold(bannerTitle(b.name ?? ''))),
    minimum: new Set(table.pity_at_least), doubtful, questions, ...poolsOf(table, counters, doubtful, questions)
  };
}

const LOWEST = { five: 5, four: 4, all: 3 } as const;

/** Narrows a history down and lays it out by day. Every word has to occur in the name of the item or of its banner. */
export function layOut(index: HistoryIndex, { ranks, tossed, pool, query }: HistoryChoice): HistoryLayout {
  const { table, days, dayOf } = index;
  const { item, banner, outcome } = table, count = item.length;
  // A bit for every word, so that each distinct name is read once and a pull costs one comparison.
  const words = [...new Set(fold(query).split(' ').filter(Boolean))], extra = words.splice(30), all = 2 ** words.length - 1;
  const found = (name: string) => words.reduce((bits, word, w) => (name.includes(word) ? bits | (1 << w) : bits), 0);
  const inItem = index.itemNames.map(found), inBanner = index.bannerNames.map(found);
  const rank = table.items.map((i) => i.rank), inPool = table.banners.map((b) => pool === null || b.pool === pool);
  const lowest = tossed ? 5 : LOWEST[ranks];
  // Between the results of a search missing pulls say nothing.
  const missing: { before: number; kind: number; ref: number }[] = [];
  if (!words.length && !tossed) {
    table.holes.forEach((hole, ref) => {
      if (!pool || pool === hole.pool) missing.push({ before: hole.before, kind: ROW.hole, ref });
    });
    const hasNoCounter = index.uncounted.some((p) => p.pool === pool);
    index.questions.forEach((q, ref) => {
      if (!pool || hasNoCounter || q.pools.has(pool)) missing.push({ before: q.before, kind: ROW.question, ref });
    });
    missing.sort((a, b) => a.before - b.before);
  }

  const most = count + missing.length + 1;
  const kinds = new Uint8Array(most), refs = new Int32Array(most), opens = new Uint8Array(most), dayTotals = new Int32Array(days.length);
  const dayRows: number[] = [], dayRefs: number[] = [], months: Month[] = [];
  let rows = 0, day = -1, told = 0, shown = 0, matching = 0, saved = 0, listed = 0;
  let fives = 0, sum = 0, runs = 0, won = 0, decided = 0, byName = false;
  const add = (kind: number, ref: number) => { kinds[rows] = kind; refs[rows] = ref; rows++; };
  const until = (i: number) => {
    while (told < missing.length && missing[told].before <= i) {
      const place = missing[told++];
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
