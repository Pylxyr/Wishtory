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
  expect(shown(table)).toEqual([
    '2026-12-15: five Furina', 'four Lion’s Roar', '2026-12-14: four Bennett', 'gap character', '2026-11-30: three Debate Club', '2026-11-29: five Mona'
  ]);
  expect(shown(table, { ranks: 'five' })).toEqual(['2026-12-15: five Furina', 'gap character', '2026-11-29: five Mona']);
  expect(shown(table, { pool: 'weapon' })).not.toContain('gap character');
  expect(shown(table, { query: 'furina' })).toEqual(['2026-12-15: five Furina']);
  expect(indexHistory(table).gaps).toEqual([{ after: 2, pool: 'character', label: 'Character', newer: '2026-12-14 12:00:00', older: '2026-11-29 12:00:00' }]);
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
