import { expect, it } from 'vitest';
import type { HistoryTable } from '../../lib/backend/types.gen';
import { indexHistory, layOut } from '../../lib/domain/history';
import { sameRow } from './place';

/** Pulls with these ids, newest first, and missing pulls before those in `holes`. */
function listed(ids: string[], holes: number[] = []) {
  const table: HistoryTable = {
    id: ids, time: ids.map((_, i) => `2026-01-${String(28 - i).padStart(2, '0')} 12:00:00`), item: ids.map(() => 0), banner: ids.map(() => 0),
    pity: ids.map(() => null), outcome: ids.map(() => null), pity_at_least: [], maybe_twice: [], starts_late: [],
    holes: holes.map((before) => ({ pool: 'character', pool_label: 'Character', from: '2026-01-01 00:00:00', to: '2026-01-02 00:00:00', before, rests_on_an_answer: false })),
    banners: [{ pool: 'character', pool_label: 'Character', name: null }],
    items: [{ name: 'Bennett', item_id: '', rank: 4, rank_is_known: true, kind: 'character' }]
  };
  const index = indexHistory(table);
  return { index, layout: layOut(index, { ranks: 'all', tossed: false, pool: null, query: '' }) };
}

it('finds the same pull again after newer ones came', () => {
  expect(sameRow(listed(['b', 'a']), listed(['d', 'c', 'b', 'a']), 1)).toBe(3);
});

it('goes by the next pull after a line about missing pulls, which has no id', () => {
  const before = listed(['c', 'b', 'a'], [1]); // c, the line, b, a
  expect(sameRow(before, listed(['d', 'c', 'b', 'a'], [2]), 1)).toBe(3);
});

it('takes the next older pull that is still there for one that is gone', () => {
  expect(sameRow(listed(['c', 'b', 'a']), listed(['d', 'c', 'a']), 1)).toBe(2);
});

it('holds nothing when none of them is left', () => {
  expect(sameRow(listed(['b', 'a']), listed(['c']), 0)).toBeNull();
});
