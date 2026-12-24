import { expect, test } from 'vitest';
import type { HistoryChoice } from '../../lib/domain/history';
import { gapWords, narrowed, nothingWords } from './words';

test('says where pulls are missing, as exactly as it is known', () => {
  const gap = (older: string, newer: string | null) => gapWords({ label: 'Character', older: `${older} 10:00:00`, newer: newer && `${newer} 10:00:00` });
  expect(gap('2026-03-03', '2026-05-09')).toBe('Some Character pulls made between Mar 3 and May 9, 2026 are missing here.');
  expect(gap('2025-12-20', '2026-01-09')).toBe('Some Character pulls made between Dec 20, 2025 and Jan 9, 2026 are missing here.');
  expect(gap('2026-03-03', '2026-03-03')).toBe('Some Character pulls made on Mar 3, 2026 are missing here.');
  expect(gap('2026-03-03', null)).toBe('Some Character pulls made after Mar 3, 2026 are missing here.');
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
