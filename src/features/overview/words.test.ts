import { expect, test } from 'vitest';
import type { PoolPity, PullPlan } from '../../lib/backend/types.gen';
import type { TimedBanner } from '../../lib/domain/banners';
import { chanceWords, fourWords, missingWords, nextWords, shortPool, softPityWords, timeLeft } from './words';

const MINUTE = 60_000, HOUR = 60 * MINUTE, DAY = 24 * HOUR;
const pool = (p: Partial<PoolPity>): PoolPity => ({
  pool: 'character', label: 'Character Event Wish', pity: 61, at_least: false, hard_pity: 90, soft_pity: 74, four_pity: 3, four_at_least: false,
  current_fours: [], rates: [], guaranteed: null, featured_odds: 55, total: 400, five_stars: 5, four_stars: 40, avg_five_pity: null, avg_four_pity: null,
  incomplete: false, recent_fives: [], recent_fours: [], ...p
});

test('a pool is called by the game’s own name for it, without the words all of them share', () => {
  const names = {
    'Character Event Wish': 'Character', 'Light Cone Event Warp': 'Light Cone', 'Stellar Warp': 'Stellar', 'Exclusive Channel': 'Exclusive', 'Bangboo Channel': 'Bangboo',
    'Collaboration Light Cone Warp': 'Collaboration Light Cone', 'Exclusive Rescreening': 'Rescreening', 'W-Engine Reverberation': 'Reverberation', "Beginners' Wish": "Beginners'", Wish: 'Wish'
  };
  for (const [label, short] of Object.entries(names)) expect(shortPool(label)).toBe(short);
});

test('the strip counts in days, and in hours once it is urgent, never more than is left', () => {
  expect([13 * DAY + 11 * HOUR, 2 * DAY, 2 * DAY - 1, DAY + 5 * HOUR, DAY, 5 * HOUR + 59 * MINUTE, 59 * MINUTE, 30_000, -5].map(timeLeft))
    .toEqual(['13 d left', '2 d left', '1 d 23 h left', '1 d 5 h left', '1 d left', '5 h left', '59 m left', 'under a minute left', 'under a minute left']);
});

test('how far soft pity is, and no more than the saved pulls prove', () => {
  expect(softPityWords(pool({ pity: 61 }))).toBe('Soft pity in 13');
  expect(softPityWords(pool({ pity: 73 }))).toBe('Soft pity in 1');
  expect(softPityWords(pool({ pity: 74 }))).toBe('In soft pity');
  expect(softPityWords(pool({ pity: 89 }))).toBe('In soft pity');
  expect(softPityWords(pool({ pity: 14, at_least: true }))).toBe('Soft pity in 60 at most');
  expect(softPityWords(pool({ pity: 80, at_least: true }))).toBe('In soft pity');
  expect(softPityWords(pool({ pity: 0 }))).toBe('Soft pity in 74');
  expect(softPityWords(pool({ pity: 0, at_least: true }))).toBe('Soft pity from pull 74'); // pulls are missing right after the last one
  expect(softPityWords(pool({ pity: 0, at_least: true, total: 0 }))).toBe('Soft pity from pull 74');
  expect(softPityWords(pool({ soft_pity: null }))).toBeNull();
});

test('a counter that is only a minimum says why', () => {
  expect(missingWords(pool({}))).toBeNull();
  expect(missingWords(pool({ incomplete: true }))).toBeNull(); // pulls are missing long ago, and this run is whole
  expect(missingWords(pool({ at_least: true, total: 0 }))).toBeNull();
  expect(missingWords(pool({ at_least: true }))).toMatch(/begin in the middle/);
  expect(missingWords(pool({ at_least: true, incomplete: true }))).toMatch(/missing/);
});

const banner = (start: number, featured5: string[], name = 'A banner'): TimedBanner => ({ id: name, pool: 'character', name, start, end: start + DAY, featured5, featured4: [] });
const name = (id: string) => ({ 1: 'Kafka', 2: 'Alice', 3: 'Robin • Summeretto' })[id];

test('who comes next and when, in one sentence', () => {
  expect(nextWords([banner(2 * DAY + HOUR, ['3'])], 0, name)).toBe('Next comes Robin • Summeretto, in 2 d');
  expect(nextWords([banner(5 * HOUR, ['1']), banner(5 * HOUR, ['2'])], 0, name)).toBe('Next come Kafka and Alice, in 5 h');
  expect(nextWords([banner(DAY, ['1', '2', '3'])], 0, name)).toBe('Next come Kafka, Alice and Robin • Summeretto, in 1 d');
  expect(nextWords([banner(DAY, ['1', '9'], 'Phase II')], 0, name)).toBe('Next comes Phase II, in 1 d'); // someone the catalog does not know yet
  expect(nextWords([banner(30_000, [], 'Phase II')], 0, name)).toBe('Next comes Phase II, in under a minute');
  expect(nextWords([], 0, name)).toBeNull();
});

test('when the next 4★ is certain', () => {
  expect(fourWords('genshin', pool({ four_pity: 3 }))).toBe('A 4★ within 7 pulls');
  expect(fourWords('zenless', pool({ four_pity: 0 }))).toBe('An A-Rank within 10 pulls');
  expect(fourWords('genshin', pool({ four_pity: 9 }))).toBe('A 4★ on the next pull');
  expect(fourWords('genshin', pool({ four_pity: 10 }))).toBe('A 4★ on the next pull'); // a 5★ can take its place
  expect(fourWords('genshin', pool({ four_pity: 4, four_at_least: true }))).toBe('A 4★ within 6 pulls'); // it can only come sooner
  expect(fourWords('genshin', pool({ four_pity: 4, four_at_least: true, incomplete: true }))).toBeNull(); // or it was among the missing ones
  expect(fourWords('genshin', pool({ total: 0 }))).toBeNull();
});

const plan = (p: Partial<PullPlan> = {}): PullPlan =>
  ({ pool: 'character', copies: 1, most_copies: 7, pity: 0, at_least: false, incomplete: false, guaranteed: null, cdf: [0, 0.006, 0.4, 0.999, 1], featured: true, ...p });

test('the chance with the pulls that are saved', () => {
  expect(chanceWords('genshin', plan(), 2)).toEqual({ chance: '40% chance', of: 'of the featured 5★' });
  expect(chanceWords('zenless', plan({ featured: false }), 1)).toEqual({ chance: 'under 1% chance', of: 'of an S-Rank' });
  expect(chanceWords('genshin', plan({ pool: 'weapon' }), 3)).toEqual({ chance: 'over 99% chance', of: 'of the 5★ you chose' });
  expect(chanceWords('star_rail', plan({ featured: false }), 900)).toEqual({ chance: '100% chance', of: 'of a 5★' });
  expect(chanceWords('genshin', plan(), 0).chance).toBe('0% chance');
});
