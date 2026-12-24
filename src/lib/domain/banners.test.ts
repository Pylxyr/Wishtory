import { expect, test } from 'vitest';
import type { BannerEntry } from '../backend/types.gen';
import { edges, runningAt, schedule, upcomingAt } from './banners';

const banner = (id: string, pool: BannerEntry['pool'], start: string, end: string): BannerEntry =>
  ({ id, game: 'genshin', pool, name: id, gacha_ids: [], start, end, featured_5: [], featured_4: [] });
const list = schedule([
  banner('weapon', 'weapon', '2026-12-01T02:00:00Z', '2026-12-20T06:59:59Z'),
  banner('late', 'character', '2026-12-01T02:00:00Z', '2026-12-22T06:59:59Z'),
  banner('soon', 'character', '2026-12-01T02:00:00Z', '2026-12-20T06:59:59Z'),
  banner('next', 'character', '2026-12-22T07:00:00Z', '2027-01-10T06:59:59Z')
]);
const ids = (banners: { id: string }[]) => banners.map((b) => b.id);

test('characters come first, and the one that ends soonest before the others', () => {
  const now = Date.parse('2026-12-10T00:00:00Z');
  expect(ids(runningAt(list, now))).toEqual(['soon', 'late', 'weapon']);
  expect(ids(upcomingAt(list, now))).toEqual(['next']);
});

test('one banner hands over to the next without a gap or an overlap', () => {
  const edge = Date.parse('2026-12-22T07:00:00Z');
  expect(ids(runningAt(list, edge - 1))).toEqual(['late']);
  expect(ids(runningAt(list, edge))).toEqual(['next']);
  expect(edges(list)).toContain(edge);
});
