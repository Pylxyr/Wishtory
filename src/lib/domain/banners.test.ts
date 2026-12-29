import { expect, test } from 'vitest';
import type { BannerEntry } from '../backend/types.gen';
import { edges, runningAt, schedule, upcomingAt } from './banners';

const banner = (id: string, pool: BannerEntry['pool'], start: string, end: string | null): BannerEntry =>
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

test('a banner nobody has named an end for stays open and comes last', () => {
  const list = schedule([
    banner('forever', 'collab', '2026-07-24T04:00:00Z', null), banner('ends', 'collab', '2026-12-01T02:00:00Z', '2026-12-20T06:59:59Z'),
    banner('older', 'collab', '2025-07-11T04:00:00Z', null)
  ]);
  expect(ids(runningAt(list, Date.parse('2026-12-10T00:00:00Z')))).toEqual(['ends', 'older', 'forever']);
  expect(ids(runningAt(list, Date.parse('2030-01-01T00:00:00Z')))).toEqual(['older', 'forever']);
  expect(edges(list), 'only what is known to happen').toEqual(['2025-07-11T04:00:00Z', '2026-07-24T04:00:00Z', '2026-12-01T02:00:00Z', '2026-12-20T07:00:00Z'].map((t) => Date.parse(t)));
});

test('one banner hands over to the next without a gap or an overlap', () => {
  const edge = Date.parse('2026-12-22T07:00:00Z');
  expect(ids(runningAt(list, edge - 1))).toEqual(['late']);
  expect(ids(runningAt(list, edge))).toEqual(['next']);
  expect(edges(list)).toContain(edge);
});
