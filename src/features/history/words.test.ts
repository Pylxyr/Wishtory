import { expect, test } from 'vitest';
import type { HistoryChoice, HistorySummary } from '../../lib/domain/history';
import { holeWords, narrowed, nothingWords, sinceWords, summaryWords } from './words';

test('says when the missing pulls were made, as exactly as it is known', () => {
  const words = (from: string | null, to: string | null) =>
    holeWords({ pool_label: 'Character', from: from && `${from} 10:00:00`, to: to && `${to} 10:00:00`, rests_on_an_answer: false });
  expect(words('2026-03-03', '2026-05-09')).toBe('Some Character pulls made between Mar 3 and May 9, 2026 are missing here.');
  expect(words('2025-12-20', '2026-01-09')).toBe('Some Character pulls made between Dec 20, 2025 and Jan 9, 2026 are missing here.');
  expect(words('2026-03-03', '2026-03-03')).toBe('Some Character pulls made on Mar 3, 2026 are missing here.');
  expect(words('2026-03-03', null)).toBe('Some Character pulls made after Mar 3, 2026 are missing here.');
  expect(words(null, '2026-03-03')).toBe('Some Character pulls made before Mar 3, 2026 are missing here.');
  expect(words(null, null)).toBe('Some Character pulls are missing here.');
});

test('does not let an answer of the person read as if the saved pulls had shown it', () => {
  expect(holeWords({ pool_label: 'Character', from: '2025-06-10 12:00:00', to: '2025-12-22 12:00:00', rests_on_an_answer: true }))
    .toBe('Going by your answer about another time, some Character pulls made between Jun 10 and Dec 22, 2025 are missing here.');
});

test('names every filter that is on when nothing is left', () => {
  const info = { r5: 'S-Rank', r4: 'A-Rank' }, none: HistoryChoice = { ranks: 'four', tossed: false, pool: null, query: ' ' };
  expect(narrowed(none)).toBe(false);
  expect(nothingWords(info, none, undefined, 1).why).toBe('No S-Rank or A-Rank is saved. 1 pull of a lower rank is hidden.');
  const all: HistoryChoice = { ranks: 'five', tossed: true, pool: 'weapon', query: 'furina ' };
  expect(narrowed(all)).toBe(true);
  expect(nothingWords(info, all, 'W-Engine Channel', 0).why).toBe('No S-Rank that was won or lost from the W-Engine Channel has “furina” in its name or its banner.');
  expect(nothingWords(info, { ...all, tossed: false, ranks: 'all', pool: null }, undefined, 0).why).toBe('No pull has “furina” in its name or its banner.');
});

test('a counter names the last one only when there was one, and says when nobody can know', () => {
  expect(sinceWords('4★', { pity: 3, atLeast: false }, true)).toBe('3 pulls since the last 4★');
  expect(sinceWords('4★', { pity: 1, atLeast: true }, true)).toBe('at least 1 pull since the last 4★');
  expect(sinceWords('4★', { pity: 6, atLeast: false }, false)).toBe('6 pulls without a 4★');
  expect(sinceWords('A-Rank', { pity: 6, atLeast: true }, false)).toBe('at least 6 pulls without an A-Rank');
  expect(sinceWords('4★', { pity: null, atLeast: false }, true)).toBe('Not known how many since the last 4★');
});

test('the summary says in how many pulls the 5★ came, and gives no luck to a search by name', () => {
  const words = (more: Partial<HistorySummary>) => {
    const { title, lines } = summaryWords('5★', { fives: 20, pulls: 1200, average: 52.54, runs: 20, won: 6, decided: 10, ...more }, 23);
    return [title, ...lines];
  };
  expect(words({})).toEqual(['20 5★ in 1,200 pulls', '52.5 pulls each on average', '6 of 10 won']);
  expect(words({ runs: 18 })[1]).toBe('52.5 pulls each on average, from 18 complete runs');
  expect(words({ fives: 0, pulls: 90, average: null, runs: 0, won: 0, decided: 0 })).toEqual(['No 5★ in 90 pulls']);
  expect(words({ fives: 1, pulls: null, average: 67, runs: 1, won: 1, decided: 1 })).toEqual(['1 5★', 'It took 67 pulls', '1 of 1 won']);
  expect(words({ fives: 0, pulls: null, average: null, runs: 0, won: 0, decided: 0 })).toEqual(['23 pulls']);
});
