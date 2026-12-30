import { describe, expect, test } from 'vitest';
import type { CollectionChoice } from '../../lib/domain/collection';
import { INFO } from '../../lib/domain/games';
import { copyWords, costWords, countedWords, levelWords, narrowed, nothingWords, shelfWords } from './words';

const choice = (more: Partial<CollectionChoice> = {}): CollectionChoice => ({ kind: 'all', rank: 'all', sort: 'newest', query: '', ...more });

test('a shelf says how many stand there, and of how many when some are left out, and to a listener in a whole sentence', () => {
  expect(shelfWords('5★', 17, 17)).toEqual({ count: '17', whole: 'You have 17 at 5★.' });
  expect(shelfWords('S-Rank', 1, 1)).toEqual({ count: '1', whole: 'You have 1 at S-Rank.' });
  expect(shelfWords('5★', 3, 17)).toEqual({ count: '3 of 17', whole: '3 of your 17 at 5★ are shown.' });
  expect(shelfWords('4★', 1, 64)).toEqual({ count: '1 of 64', whole: '1 of your 64 at 4★ is shown.' });
});

test('nothing found names every filter that is on', () => {
  expect(nothingWords(INFO.genshin, choice({ kind: 'weapon', query: ' qi ' }))).toBe('No weapon named “qi”');
  expect(nothingWords(INFO.star_rail, choice({ kind: 'weapon', rank: 5 }))).toBe('No 5★ Light Cone yet');
  expect(nothingWords(INFO.zenless, choice({ kind: 'bangboo', rank: 4, query: 'x' }))).toBe('No A-Rank Bangboo named “x”');
  expect(nothingWords(INFO.zenless, choice({ rank: 5, query: 'x' }))).toBe('No S-Rank named “x”');
  expect(nothingWords(INFO.genshin, choice({ query: 'x' }))).toBe('Nobody and nothing named “x”');
  expect([choice(), choice({ sort: 'name' }), choice({ query: ' ' }), choice({ rank: 5 }), choice({ query: 'x' })].map(narrowed)).toEqual([false, false, false, true, true]);
});

describe('what it cost', () => {
  const day = (time: string) => ({ time: `${time} 12:00:00` });
  const three = [day('2026-12-03'), day('2026-05-12'), day('2025-01-20')];
  test('is one sum, for one copy or all of them', () => {
    expect(costWords({ kind: 'known', pulls: 214 }, three)).toEqual({ sum: '214 pulls', rest: 'for 3 copies' });
    expect(costWords({ kind: 'known', pulls: 1 }, three.slice(0, 1))).toEqual({ sum: '1 pull', rest: '' });
    expect(costWords({ kind: 'minimum', pulls: 74 }, three.slice(0, 1))).toEqual({ sum: 'At least 74 pulls', rest: '' });
  });
  test('and where that is not known, which copy it is not known of', () => {
    const words = (which: number[], came = three) => costWords({ kind: 'unknown', which }, came);
    expect(words([2])).toEqual({ sum: null, rest: 'What the first one cost is not known' });
    expect(words([1]).rest).toBe('What the one from May 12, 2026 cost is not known');
    expect(words([0, 2]).rest).toBe('What 2 of the 3 cost is not known');
    expect(words([0, 1, 2]).rest).toBe('What they cost is not known');
    expect(words([0], three.slice(0, 1)).rest).toBe('What it cost is not known');
  });
});

test('copies in the words of each game, with those that are to spare', () => {
  expect(copyWords('genshin', 'character', 3)).toBe('Constellation 2');
  expect(copyWords('star_rail', 'weapon', 7)).toBe('Superimposition 5, and 2 more');
  expect(copyWords('zenless', 'bangboo', 1)).toBe('One copy');
  expect(copyWords('zenless', 'bangboo', 3)).toBe('3 copies');
});

describe('nobody takes the counts for all that is in the game', () => {
  test('the wall says what they leave out, with a Stella Fortuna only where there is one', () => {
    expect(countedWords('genshin')).toEqual({ long: 'Counts saved pulls, not what came free from events, shops or a Stella Fortuna.', short: 'From your pulls only, without free copies.' });
    expect(countedWords('star_rail').long).toBe('Counts saved pulls, not what came free from events or shops.');
    expect(countedWords('zenless')).toEqual(countedWords('star_rail'));
  });
  test('and the stage says it at the level itself', () => {
    expect(levelWords('genshin', 'character', 3)).toBe('Constellation 2 from your pulls');
    expect(levelWords('star_rail', 'weapon', 7)).toBe('Superimposition 5 from your pulls, and 2 more');
    expect(levelWords('zenless', 'bangboo', 1)).toBe('One copy from your pulls');
  });
});
