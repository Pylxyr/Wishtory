import { expect, test } from 'vitest';
import type { HistoryItem, HistoryTable, PullOutcome } from '../backend/types.gen';
import { bannerTitle, indexHistory, layOut, ROW, type HistoryChoice, type HistoryLayout } from './history';

const ITEMS: HistoryItem[] = [
  { item_id: '1', name: 'Furina', kind: 'character', rank: 5, rank_is_known: true },
  { item_id: '2', name: 'Bennett', kind: 'character', rank: 4, rank_is_known: true },
  { item_id: '3', name: 'Debate Club', kind: 'weapon', rank: 3, rank_is_known: true },
  { item_id: '4', name: 'Lion’s Roar', kind: 'weapon', rank: 4, rank_is_known: true },
  { item_id: '5', name: 'Mona', kind: 'character', rank: 5, rank_is_known: true }
];
const BANNERS: HistoryTable['banners'] = [
  { pool: 'character', pool_label: 'Character', name: 'Moment of Bloom (Furina, Hu Tao)' }, { pool: 'weapon', pool_label: 'Weapon', name: null }, { pool: null, pool_label: '999', name: null }
];
type Pull = [day: string, item: string, banner?: number, more?: { pity?: number; atLeast?: boolean; outcome?: PullOutcome }];

/** A history, newest pull first. */
function history(pulls: Pull[]): HistoryTable {
  const table: HistoryTable = { items: ITEMS, banners: BANNERS, id: [],
    time: [], item: [], banner: [], pity: [], maybe_twice: [], pity_at_least: [], outcome: [] };
  pulls.forEach(([day, name, banner = 0, { pity, atLeast, outcome } = {}], i) => {
    table.id.push(String(i)); table.time.push(`${day} 12:00:00`); table.item.push(ITEMS.findIndex((x) => x.name === name)); table.banner.push(banner);
    table.pity.push(pity ?? null); table.outcome.push(outcome ?? null);
    if (atLeast) table.pity_at_least.push(i);
  });
  return table;
}
const ALL: HistoryChoice = { ranks: 'all', tossed: false, pool: null, query: '' };
const KIND = Object.fromEntries(Object.entries(ROW).map(([name, kind]) => [kind, name]));
/** The rows as words: "five Furina", "gap weapon", with "2026-12-15: " before the first one of a day. */
function rows(table: HistoryTable, layout: HistoryLayout, index = indexHistory(table)): string[] {
  return [...layout.kinds].map((kind, r) => {
    const ref = layout.refs[r];
    const what = kind === ROW.gap ? index.gaps[ref].pool : kind === ROW.start ? '' : table.items[table.item[ref]].name;
    const day = layout.opens[r] ? `${index.days[layout.dayRefs[layout.dayRows.indexOf(r)]]}: ` : '';
    return `${day}${KIND[kind]} ${what}`.trim();
  });
}
const shown = (table: HistoryTable, choice: Partial<HistoryChoice> = {}, counters: Parameters<typeof indexHistory>[1] = []) => {
  const index = indexHistory(table, counters);
  return rows(table, layOut(index, { ...ALL, ...choice }), index);
};

/** The counter of a pool in which the core has found that pulls are missing. */
const holed = (pool: 'character' | 'weapon') => ({ pool, pity: 0, at_least: false, incomplete: true, total: 9 });

const TABLE = history([
  ['2026-12-15', 'Debate Club'], ['2026-12-15', 'Furina', 0, { pity: 74, outcome: 'win' }], ['2026-12-15', 'Lion’s Roar', 1, { pity: 9 }],
  ['2026-12-01', 'Debate Club'],
  ['2026-11-30', 'Bennett', 0, { pity: 4 }], ['2026-11-30', 'Mona', 0, { pity: 80, outcome: 'loss' }], ['2026-11-30', 'Furina', 0, { pity: 12, outcome: 'guaranteed' }]
]);

test('a day begins with its newest pull that is listed, and one without any is not there', () => {
  expect(shown(TABLE)).toEqual([
    '2026-12-15: three Debate Club', 'five Furina', 'four Lion’s Roar', '2026-12-01: three Debate Club', '2026-11-30: four Bennett', 'five Mona', 'five Furina'
  ]);
  expect(shown(TABLE, { ranks: 'four' })).toEqual(['2026-12-15: five Furina', 'four Lion’s Roar', '2026-11-30: four Bennett', 'five Mona', 'five Furina']);
  expect(shown(TABLE, { ranks: 'five' })).toEqual(['2026-12-15: five Furina', '2026-11-30: five Mona', 'five Furina']);
});

test('a day counts what it had, also what is not listed, in the chosen pool', () => {
  const index = indexHistory(TABLE);
  expect([...layOut(index, { ...ALL, ranks: 'five' }).dayTotals]).toEqual([3, 1, 3]);
  expect([...layOut(index, { ...ALL, ranks: 'five', query: 'furina' }).dayTotals]).toEqual([3, 1, 3]);
  expect([...layOut(index, { ...ALL, pool: 'weapon' }).dayTotals]).toEqual([1, 0, 0]);
});

test('only what was won or lost leaves out the guaranteed ones', () => {
  expect(shown(TABLE, { tossed: true })).toEqual(['2026-12-15: five Furina', '2026-11-30: five Mona']);
});

test('every word has to occur, in the item or in the title of its banner, but not in who was featured', () => {
  expect(shown(TABLE, { query: 'LIONS' })).toEqual(['2026-12-15: four Lion’s Roar']);
  expect(shown(TABLE, { query: 'bloom mona' })).toEqual(['2026-11-30: five Mona']);
  expect(shown(TABLE, { query: 'furina mona' })).toEqual([]);
  expect(shown(TABLE, { query: 'furina' })).toEqual(['2026-12-15: five Furina', '2026-11-30: five Furina']);
  expect(bannerTitle('Moment of Bloom (Furina, Hu Tao)')).toBe('Moment of Bloom');
  expect(bannerTitle('Moment of Bloom')).toBe('Moment of Bloom');
});

test('what the ranks hide is still counted as matching', () => {
  const { shown: listed, matching } = layOut(indexHistory(TABLE), { ...ALL, ranks: 'four', query: 'debate' });
  expect([listed, matching]).toEqual([0, 2]);
});

test('months know where they begin, what they had and which 5★ are listed', () => {
  expect(layOut(indexHistory(TABLE), { ...ALL, ranks: 'four' }).months).toEqual([
    { month: '2026-12', row: 0, pulls: 4, fives: [1] }, { month: '2026-11', row: 2, pulls: 3, fives: [5, 6] }
  ]);
});

test('missing pulls have a line where the run that reaches into them began', () => {
  // Furina took at least 2 pulls: she and Bennett are saved, and what came before him in that pool is not.
  const table = history([
    ['2026-12-15', 'Furina', 0, { pity: 2, atLeast: true }], ['2026-12-15', 'Lion’s Roar', 1, { pity: 1 }], ['2026-12-14', 'Bennett', 0, { pity: 1, atLeast: true }],
    ['2026-11-30', 'Debate Club', 1], ['2026-11-29', 'Mona', 0, { pity: 1 }]
  ]);
  const counters = [holed('character')];
  expect(shown(table, {}, counters)).toEqual([
    '2026-12-15: five Furina', 'four Lion’s Roar', '2026-12-14: four Bennett', 'gap character', '2026-11-30: three Debate Club', '2026-11-29: five Mona'
  ]);
  expect(shown(table, { ranks: 'five' }, counters)).toEqual(['2026-12-15: five Furina', 'gap character', '2026-11-29: five Mona']);
  expect(shown(table, { pool: 'weapon' }, counters)).not.toContain('gap character');
  expect(shown(table, { query: 'furina' }, counters)).toEqual(['2026-12-15: five Furina']);
  expect(indexHistory(table, counters).gaps).toEqual([{ after: 2, pool: 'character', label: 'Character', newer: '2026-12-14 12:00:00', older: '2026-11-29 12:00:00' }]);
});

test('a history that begins in the middle says so at its end, for the pools it is true of', () => {
  const table = history([['2026-12-15', 'Furina', 0, { pity: 2, atLeast: true }], ['2026-12-14', 'Debate Club'], ['2026-12-13', 'Debate Club', 1]]);
  expect(shown(table).at(-1)).toBe('start');
  expect(shown(table, { pool: 'character' }).at(-1)).toBe('start');
  expect(shown(table, { pool: 'weapon' }).at(-1)).toBe('2026-12-13: three Debate Club');
});

test('missing pulls in a run that is still open are found by its counter', () => {
  const table = history([['2026-12-15', 'Debate Club', 1], ['2026-12-14', 'Debate Club'], ['2026-12-13', 'Debate Club'], ['2026-12-12', 'Furina', 0, { pity: 7 }]]);
  const open = (pity: number, incomplete = true) => [{ pool: 'character' as const, pity, at_least: true, incomplete, total: 3 }];
  expect(shown(table, {}, open(2))).toEqual(['2026-12-15: three Debate Club', '2026-12-14: three Debate Club', '2026-12-13: three Debate Club', 'gap character', '2026-12-12: five Furina']);
  expect(shown(table, {}, open(0)).slice(0, 3)).toEqual(['2026-12-15: three Debate Club', 'gap character', '2026-12-14: three Debate Club']);
  // Nothing was ever saved before the open run: it began before the first saved pull.
  const young = history([['2026-12-15', 'Debate Club'], ['2026-12-14', 'Debate Club']]);
  expect(shown(young, {}, [{ pool: 'character', pity: 2, at_least: true, incomplete: false, total: 2 }]).at(-1)).toBe('start');
  expect(shown(young, {}, [{ pool: 'weapon', pity: 0, at_least: true, incomplete: false, total: 0 }])).toEqual(['2026-12-15: three Debate Club', '2026-12-14: three Debate Club']);
});

test('no pulls, and pulls of a wish nobody knows', () => {
  expect(shown(history([]))).toEqual([]);
  const strange = history([['2026-12-15', 'Furina', 2, { pity: 3, atLeast: true }]]);
  expect(shown(strange)).toEqual(['2026-12-15: five Furina']);
});

test('a possible repeat is marked in the list but counts nowhere, including day and month totals', () => {
  const index = indexHistory({ ...TABLE, maybe_twice: [1] });
  const layout = layOut(index, { ...ALL, ranks: 'four' });
  expect([...layout.refs]).toEqual([1, 2, 4, 5, 6]);
  expect([layout.shown, layout.matching, layout.dayTotals[0], layout.months[0].pulls, layout.months[0].fives]).toEqual([4, 6, 2, 3, []]);
  expect(index.doubtful.has(1)).toBe(true);
});

test('the summary counts every pull its 5★ were found in, whichever ranks are listed', () => {
  const index = indexHistory({ ...TABLE, pity_at_least: [5] });
  const all = { fives: 3, pulls: 7, average: 43, runs: 2, won: 1, decided: 2 };
  for (const choice of [ALL, { ...ALL, ranks: 'four' }, { ...ALL, ranks: 'five' }, { ...ALL, tossed: true }] as const) expect(layOut(index, choice).summary).toEqual(all);
  expect(layOut(index, { ...ALL, pool: 'weapon', ranks: 'five' }).summary).toEqual({ fives: 0, pulls: 1, average: null, runs: 0, won: 0, decided: 0 });
  // The pulls of a banner say how lucky it was, those that have a name in common say nothing.
  expect(layOut(index, { ...ALL, query: 'bloom', ranks: 'five' }).summary).toEqual({ ...all, pulls: 6 });
  expect(layOut(index, { ...ALL, query: 'mona' }).summary).toEqual({ fives: 1, pulls: null, average: null, runs: 0, won: 0, decided: 1 });
});

test('the count is measured against the pulls of the chosen pool', () => {
  const index = indexHistory({ ...TABLE, maybe_twice: [0] });
  expect([layOut(index, { ...ALL, ranks: 'five' }).saved, layOut(index, { ...ALL, pool: 'weapon', query: 'x' }).saved]).toEqual([6, 1]);
});

test('search checks even the last word of a long paste', () => {
  expect(shown(TABLE, { query: 'f '.repeat(30) + 'never' })).toEqual([]);
});

test('an account question stands once at its real time, even after an answer or filtering by pool', () => {
  const from = '2026-12-02 00:00:00', to = '2026-12-10 23:59:59';
  const table = history([
    ['2026-12-15', 'Furina', 0, { pity: 1, atLeast: true }], ['2026-12-01', 'Debate Club', 1], ['2026-11-30', 'Mona']
  ]);
  const counters = (['character', 'weapon'] as const).map((pool) => ({
    pool, pity: 0, at_least: false, incomplete: true, total: 1, gaps: [{ from, to, missing: null }]
  }));
  const index = indexHistory(table, counters);
  expect([...layOut(index, ALL).kinds]).toEqual([ROW.five, ROW.question, ROW.three, ROW.five]);
  expect([...layOut(index, { ...ALL, pool: 'weapon' }).kinds]).toEqual([ROW.question, ROW.three]);
  expect([...layOut(index, { ...ALL, query: 'Mona' }).kinds]).toEqual([ROW.five]);
  const answered = indexHistory(TABLE, [{ ...counters[0], gaps: [{ from: null, to: '2026-01-01 00:00:00', missing: 'nothing' }] }]);
  expect(layOut(answered, ALL).kinds.at(-1)).toBe(ROW.question);
});

test('an unknown rarity interrupts a run without proving there are missing pulls', () => {
  const table = history([['2026-12-15', 'Furina', 0, { pity: 1, atLeast: true }], ['2026-12-01', 'Debate Club']]);
  table.items = table.items.map((item) => ({ ...item, rank_is_known: item.rank !== 3 }));
  expect(shown(table)).toEqual(['2026-12-15: five Furina', '2026-12-01: three Debate Club']);
});

const ten = (day: string, ...stars: Pull[]): Pull[] => [...stars, ...Array.from({ length: 10 - stars.length }, (): Pull => [day, 'Debate Club'])];

test('a ten-pull whose order is not known has no pulls missing before or after it', () => {
  // Mona took at least 2 pulls, since somewhere in the ten that has Furina; that ten came after another 4★ and 5★.
  const table = history([
    ['2026-12-15', 'Mona', 0, { pity: 2, atLeast: true }], ['2026-12-14', 'Debate Club'],
    ...ten('2026-12-10', ['2026-12-10', 'Furina', 0, { pity: 4, atLeast: true }], ['2026-12-10', 'Bennett', 0, { pity: 3, atLeast: true }]),
    ['2026-12-02', 'Debate Club'], ['2026-12-01', 'Debate Club'], ['2026-11-30', 'Lion’s Roar'], ['2026-11-29', 'Furina', 0, { pity: 5 }], ['2026-11-28', 'Debate Club']
  ]);
  const gaps = (incomplete: boolean) => indexHistory(table, [{ ...holed('character'), incomplete }]).gaps;
  expect(gaps(false)).toEqual([]);
  expect(gaps(true)).toEqual([]); // others are missing, and nothing says that it is here
});

test('a hole that shows late is told with all the time it can lie in, and one inside a second with that second', () => {
  const found = (pulls: Pull[]) => indexHistory(history(pulls), [holed('character')]).gaps.map(({ after, older, newer }) => [after, older.slice(0, 10), newer?.slice(0, 10)]);
  const older: Pull[] = [['2026-10-05', 'Debate Club'], ['2026-10-04', 'Mona'], ['2026-10-03', 'Debate Club'], ['2026-10-02', 'Bennett'], ['2026-10-01', 'Debate Club']];
  expect(found([['2026-12-15', 'Furina', 0, { pity: 1, atLeast: true }], ...older])).toEqual([[0, '2026-10-02', '2026-12-15']]);
  expect(found([['2026-12-15', 'Furina', 0, { pity: 1, atLeast: true }], ['2026-12-15', 'Debate Club'], ...older])).toEqual([[0, '2026-12-15', '2026-12-15']]);
});

test('a pool without a counter can still be chosen, and what is asked about the account covers it', () => {
  const table = history([['2026-12-15', 'Furina', 0, { pity: 1, atLeast: true }], ['2026-12-01', 'Bennett', 3, { pity: 2, atLeast: true }], ['2026-12-01', 'Debate Club', 3]]);
  table.banners = [...BANNERS, { pool: 'beginner', pool_label: "Beginners'", name: null }];
  const counter = { ...holed('character'), gaps: [{ from: null, to: '2026-11-30 23:59:59', missing: null }] };
  const index = indexHistory(table, [counter]);
  expect(index.uncounted).toEqual([{ pool: 'beginner', label: "Beginners'", total: 2 }]);
  expect([...layOut(index, ALL).kinds]).toEqual([ROW.five, ROW.four, ROW.three, ROW.question]);
  expect([...layOut(index, { ...ALL, pool: 'beginner' }).kinds]).toEqual([ROW.four, ROW.three, ROW.question]);
  expect(indexHistory(TABLE, [holed('character'), holed('weapon')]).uncounted).toEqual([]);
});
