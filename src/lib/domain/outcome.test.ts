import { expect, test } from 'vitest';
import type { PoolPity } from '../backend/types.gen';
import { guaranteeWords, oddsName, outcomeWords } from './outcome';

const pool = (over: Partial<PoolPity>) => ({ pool: 'character', featured_odds: 50, guaranteed: false, incomplete: false, at_least: false, five_stars: 3, ...over }) as PoolPity;

test('odds have the name players use, also since Genshin raised them to 55', () => {
  expect([50, 55, 75, 60].map(oddsName)).toEqual(['50/50', '50/50', '75/25', '60/40']);
});

test('a result has one word and one colour, and nothing is said where nothing was at stake', () => {
  expect(outcomeWords('win', 50)).toMatchObject({ text: 'Won 50/50', tone: 'gold' });
  expect(outcomeWords('loss', 75)).toMatchObject({ text: 'Lost 75/25', tone: 'muted' });
  expect(outcomeWords('guaranteed', 50)).toMatchObject({ text: 'Guaranteed' });
  expect(outcomeWords(null, 50)).toMatchObject({ text: 'Not known yet', tone: 'muted' });
  expect(outcomeWords(null, null)).toBeNull();
  // The marks differ too, so that nobody has to tell the colours apart.
  const marks = (['win', 'loss', 'guaranteed', null] as const).map((o) => outcomeWords(o, 50)!.mark);
  expect(new Set(marks).size).toBe(marks.length);
});

test('the guarantee is only promised when the saved pulls prove it', () => {
  expect(guaranteeWords('genshin', pool({ guaranteed: true }))).toEqual({ short: 'Guaranteed', sentence: 'Next 5★ is guaranteed', tone: 'gold', why: null });
  expect(guaranteeWords('zenless', pool({ guaranteed: true }))?.sentence).toBe('Next S-Rank is guaranteed');
  expect(guaranteeWords('star_rail', pool({ featured_odds: 75 }))).toMatchObject({ short: '75/25', sentence: 'Next 5★ is a 75/25', why: null });
  expect(guaranteeWords('genshin', pool({ featured_odds: null, guaranteed: null }))).toBeNull();
});

test('in the weapon pool of Genshin the guarantee is for one of two', () => {
  const weapon = { pool: 'weapon', featured_odds: 75, guaranteed: true } as const;
  expect(guaranteeWords('genshin', pool(weapon))).toMatchObject({ short: '1 of 2 guaranteed', sentence: 'One of the two is guaranteed' });
  expect(guaranteeWords('star_rail', pool(weapon))?.sentence).toBe('Next 5★ is guaranteed');
});

test('what is not known says so, and why', () => {
  const why = (over: Partial<PoolPity>) => guaranteeWords('genshin', pool({ guaranteed: null, ...over }));
  expect(why({})).toMatchObject({ short: 'Not known yet', sentence: 'Not known yet if the next 5★ is guaranteed', tone: 'muted' });
  expect(why({})!.why).toMatch(/last 5★ here was the featured one\. Wishtory knows it again after your next 5★\.$/);
  expect(why({ incomplete: true, at_least: true })!.why).toMatch(/^Pulls may be missing here/);
  expect(why({ incomplete: true })!.why, 'it names no time, so the pulls after your last 5★ need not be the reason').not.toMatch(/missing/);
  expect(why({ five_stars: 0 })!.why).toMatch(/^No 5★ is saved/);
});
