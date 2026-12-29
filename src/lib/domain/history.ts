import type { Gap as AccountGap, HistoryTable, PoolKey, PoolPity } from '../backend/types.gen';
import { fold } from './search';

/** What a row of the list is. A pull has its rank. */
export const ROW = { question: 0, gap: 1, start: 2, three: 3, four: 4, five: 5 } as const;

/**
 * A place where pulls of a pool are missing, right after (older than) the pull at `after`; -1 is above the newest one.
 * `older` and `newer` are the times of the saved pulls on both sides, `newer` null when none has been saved since.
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
  /** Pulls that are listed, and pulls that would be with every rank. */
  shown: number; matching: number;
  /** Includes possible repeats, to show them even when nothing else matches. */
  listed: number;
  summary: { fives: number; average: number | null; won: number; decided: number };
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

/**
 * Where pulls are missing. The table does not say it, but a pity that is only a minimum was counted from that place, so it
 * lies as many pulls of the pool back. `counters` tell the same about the runs that are still open.
 */
function findGaps(
  table: HistoryTable, counters: readonly Counter[], doubtful: ReadonlySet<number>
): Pick<HistoryIndex, 'gaps' | 'startsLate'> {
  const gaps = new Map<string, Gap>(), startsLate = new Set<PoolKey>();
  const open = counters.filter((c) => c.at_least && c.total > 0);
  if (!open.length && !table.pity_at_least.length) return { gaps: [], startsLate };

  const poolOf = table.banners.map((b) => b.pool);
  /** The pulls of each pool, newest first, and the place of every pull among them. */
  const pulls = new Map<PoolKey, number[]>(), place = new Int32Array(table.item.length);
  for (let i = 0; i < place.length; i++) {
    const pool = poolOf[table.banner[i]];
    if (pool === null || doubtful.has(i)) continue;
    let list = pulls.get(pool);
    if (!list) pulls.set(pool, (list = []));
    place[i] = list.push(i) - 1;
  }
  /** The run of a pool whose oldest known pull is number `last` among them began in a gap, or before all of them. */
  const begins = (pool: PoolKey, last: number) => {
    const list = pulls.get(pool);
    if (!list) return;
    // The core stops a counter both at a known hole and at an unanswered interval. Only the latter can take an answer.
    const before = table.time[list[last + 1]], since = table.time[list[last]];
    const intervals = counters.find((c) => c.pool === pool)?.gaps;
    if (intervals?.some((gap) => gap.missing !== 'nothing' && (!before || gap.to > before) && (!since || gap.to < since))) return;
    if (before && !table.items[table.item[list[last + 1]]].rank_is_known) return;
    if (last >= list.length - 1) { startsLate.add(pool); return; }
    const after = last < 0 ? list[0] - 1 : list[last], newer = last < 0 ? null : table.time[list[last]];
    gaps.set(`${pool}|${after}`, { after, pool, label: table.banners[table.banner[list[0]]].pool_label, older: table.time[list[last + 1]], newer });
  };
  for (const { pool, pity } of open) begins(pool, pity - 1);
  for (const i of table.pity_at_least) {
    const pool = poolOf[table.banner[i]], pity = table.pity[i];
    if (pool !== null && pity !== null) begins(pool, place[i] + pity - 1);
  }
  return { gaps: [...gaps.values()].sort((a, b) => a.after - b.after), startsLate };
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
    index.questions.forEach((q, ref) => {
      if (!pool || q.pools.has(pool)) missing.push({ after: q.after, kind: ROW.question, ref });
    });
    missing.sort((a, b) => a.after - b.after);
  }

  const most = count + missing.length + 1;
  const kinds = new Uint8Array(most), refs = new Int32Array(most), opens = new Uint8Array(most), dayTotals = new Int32Array(days.length);
  const dayRows: number[] = [], dayRefs: number[] = [], months: Month[] = [];
  let rows = 0, day = -1, gap = 0, shown = 0, matching = 0;
  let listed = 0, fives = 0, sum = 0, runs = 0, won = 0, decided = 0;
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
    if (!doubtful) dayTotals[dayOf[i]]++;
    if ((inItem[item[i]] | inBanner[banner[i]]) !== all) continue;
    if (extra.length && !extra.every((word) => index.itemNames[item[i]].includes(word) || index.bannerNames[banner[i]].includes(word))) continue;
    if (!doubtful) matching++;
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
    if (!doubtful && rank[item[i]] === 5) {
      months[months.length - 1].fives.push(i);
      fives++;
      const pity = table.pity[i];
      if (pity !== null && !index.minimum.has(i)) { sum += pity; runs++; }
      if (outcome[i] === 'win') won++;
      if (outcome[i] === 'win' || outcome[i] === 'loss') decided++;
    }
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
  const summary = { fives, average: runs ? sum / runs : null, won, decided };
  return { kinds: kinds.subarray(0, rows), refs: refs.subarray(0, rows), opens, dayRows, dayRefs, dayTotals,
    months, shown, matching, listed, summary };
}
