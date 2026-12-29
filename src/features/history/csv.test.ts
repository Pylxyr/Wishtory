import { expect, test } from 'vitest';
import type { HistoryTable } from '../../lib/backend/types.gen';
import { indexHistory, layOut } from '../../lib/domain/history';
import { historyCsv } from './csv';

const table: HistoryTable = {
  items: [
  { item_id: '1', name: 'Furina', kind: 'character', rank: 5, rank_is_known: true },
  { item_id: '2', name: '=Debate, Club', kind: 'weapon', rank: 3, rank_is_known: true }],
  banners: [{ pool: 'character', pool_label: 'Character', name: 'Moment of Bloom (Furina, Hu Tao)' }],
  id: ['2', '1'], time: ['2026-12-15 12:00:00', '2026-12-14 09:30:00'], item: [0, 1], banner: [0, 0],
  pity: [14, null], maybe_twice: [], pity_at_least: [0], outcome: ['win', null], holes: [], starts_late: []
};
const csv = (ranks: 'five' | 'all') => historyCsv(table, layOut(indexHistory(table), { ranks, tossed: false, pool: null, query: '' }));

test('writes the pulls that are listed, without the headings between them', async () => {
  expect((await csv('all')).split('\n')).toEqual([
    'Time,Item,Kind,Rank,Pool,Banner,Pity,Pity is a minimum,Result',
    '2026-12-15 12:00:00,Furina,character,5,Character,"Moment of Bloom (Furina, Hu Tao)",14,yes,Won',
    `2026-12-14 09:30:00,"'=Debate, Club",weapon,3,Character,"Moment of Bloom (Furina, Hu Tao)",,,`
  ]);
  expect((await csv('five')).split('\n')).toHaveLength(2);
});

test('the spreadsheet flags doubtful pulls and leaves an unknown rarity blank', async () => {
  const uncertain = { ...table, items: table.items.map((item) => ({ ...item, rank_is_known: item.rank !== 3 })), maybe_twice: [0] };
  const layout = layOut(indexHistory(uncertain), { ranks: 'all', tossed: false, pool: null, query: '' });
  const [header, first, second] = (await historyCsv(uncertain, layout)).split('\n');
  expect(header).toContain('Possible repeat');
  expect(first).toMatch(/,yes$/);
  expect(second).toContain('weapon,,Character');
});
