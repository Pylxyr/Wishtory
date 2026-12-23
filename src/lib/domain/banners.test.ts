import { expect, test } from 'vitest';
import type { BannerEntry } from '../backend/types.gen';
import { edges, poolOf, runningAt, schedule, upcomingAt } from './banners';
import { toMoment } from './time';

const banner = (id: string, pool: BannerEntry['pool'], start: string, end: string, game: BannerEntry['game'] = 'genshin'): BannerEntry =>
  ({ id, game, pool, name: id, gacha_ids: [], start, end, featured_5: [], featured_4: [] });
const list = [
  banner('weapon', 'weapon', '2026-12-01 10:00:00', '2026-12-20 14:59:59'),
  banner('late', 'character', '2026-12-01 10:00:00', '2026-12-22 14:59:59'),
  banner('soon', 'character', '2026-12-01 10:00:00', '2026-12-20 14:59:59'),
  banner('next', 'character', '2026-12-22 15:00:00', '2027-01-10 14:59:59'),
  banner('other-game', 'character', '2026-12-01 10:00:00', '2026-12-22 14:59:59', 'zenless')
];
const ids = (banners: { id: string }[]) => banners.map((b) => b.id);

test('characters come first, and the one that ends soonest before the others', () => {
  const asia = schedule(list, 'genshin', 8);
  expect(ids(runningAt(asia, toMoment('2026-12-10 00:00:00', 8)))).toEqual(['soon', 'late', 'weapon']);
  expect(ids(upcomingAt(asia, toMoment('2026-12-10 00:00:00', 8)))).toEqual(['next']);
});

test('one banner hands over to the next without a gap or an overlap', () => {
  const asia = schedule(list, 'genshin', 8);
  expect(ids(runningAt(asia, toMoment('2026-12-22 14:59:59', 8)))).toEqual(['late']);
  expect(ids(runningAt(asia, toMoment('2026-12-22 15:00:00', 8)))).toEqual(['next']);
  expect(edges(asia)).toContain(toMoment('2026-12-22 15:00:00', 8));
});

test('a banner opens at a different moment on each server', () => {
  const moment = toMoment('2026-12-22 15:00:00', 8);
  expect(ids(runningAt(schedule(list, 'genshin', 8), moment))).toEqual(['next']);
  expect(ids(runningAt(schedule(list, 'genshin', -5), moment))).toEqual(['late']);
});

test('Zenless rerun periods belong to their own pools', () => {
  expect(poolOf({ id: 'nap-character-2026-08-19-rescreening', pool: 'character' })).toBe('rescreening');
  expect(poolOf({ id: 'nap-weapon-2026-08-19-reverberation', pool: 'weapon' })).toBe('reverberation');
  expect(poolOf({ id: 'nap-weapon-2026-08-19', pool: 'weapon' })).toBe('weapon');
});
