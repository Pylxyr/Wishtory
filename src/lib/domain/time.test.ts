import { expect, test } from 'vitest';
import {
  ago, catalogLabel, dateLabel, dayLabel, duration, gapSentence, gapWords, likelyServerZone, monthLabel, toMoment, toServerTime, utcLabel
} from './time';

test('a server time is a different moment on each server', () => {
  expect(toMoment('2026-12-15 15:00:00', 8)).toBe(Date.UTC(2026, 11, 15, 7));
  expect(toMoment('2026-12-15 15:00:00', -5)).toBe(Date.UTC(2026, 11, 15, 20));
  expect(toServerTime(toMoment('2026-12-31 23:30:00', -5), -5)).toBe('2026-12-31 23:30:00');
});

test('time left is never rounded up', () => {
  const [m, h, d] = [60_000, 3_600_000, 86_400_000];
  expect(duration(13 * d + 11 * h + 24 * m + 59_999)).toBe('13 d 11 h 24 m');
  expect(duration(d)).toBe('1 d 0 h 0 m');
  expect(duration(5 * h)).toBe('5 h 0 m');
  expect(duration(61_000)).toBe('1 m');
  expect(duration(59_000)).toBe('under a minute');
  expect(duration(-5)).toBe('under a minute');
});

test('how long ago', () => {
  const now = Date.UTC(2026, 11, 22);
  expect([10_000, 300_000, 3 * 3_600_000, 47 * 3_600_000, 5 * 86_400_000].map((ms) => ago(now - ms, now))).toEqual(['just now', '5 min ago', '3 h ago', '47 h ago', '5 d ago']);
  expect(ago(now + 60_000, now)).toBe('just now'); // a clock that was set back
});

test('labels', () => {
  expect(dayLabel('2026-12-05 03:00:00')).toBe('Dec 5');
  expect(dateLabel('2026-12-05 03:00:00')).toBe('Dec 5, 2026');
  expect(monthLabel('2024-05')).toBe('May 2024');
  expect([8, 0, -5].map(utcLabel)).toEqual(['UTC+8', 'UTC', 'UTC-5']);
  expect(catalogLabel('2026-12-04T03:33:41Z')).toBe('2026.12.04');
  expect(catalogLabel(null)).toBe('unknown date');
});

test('a time without saved pulls is told by the days of the pulls around it, with a year only where that is not this one', () => {
  const now = Date.UTC(2026, 11, 22), words = (from: string | null, to: string) => gapWords({ from, to }, now).replaceAll('\u00a0', ' ');
  expect(words('2026-03-03 18:20:32', '2026-09-20 21:04:10')).toBe('between Mar 3 and Sep 20');
  expect(words('2025-03-03 18:20:32', '2025-09-20 21:04:10')).toBe('between Mar 3 and Sep 20, 2025');
  expect(words('2025-11-03 18:20:32', '2026-02-20 21:04:10')).toBe('between Nov 3, 2025 and Feb 20, 2026');
  expect(words('2026-03-03 14:05:01', '2026-03-03 18:19:59')).toBe('between 14:05 and 18:20 on Mar 3');
  expect(words(null, '2026-03-03 09:00:00')).toBe('before Mar 3');
  // The first day that is saved from its first second on, and the last one that is saved to its end.
  expect(words(null, '2025-12-31 23:59:59')).toBe('before Jan 1');
  expect(words('2025-06-01 00:00:00', '2025-07-01 23:59:59')).toBe('between May 31 and Jul 2, 2025');
});

test('without an account the nearest server is assumed', () => {
  expect([-8, -5, -3, 0, 1, 3, 5.5, 8, 11].map((offset) => likelyServerZone(offset))).toEqual([-5, -5, -5, 1, 1, 1, 8, 8, 8]);
});

test('a time without saved pulls is asked about, and told, in one wording', () => {
  // The question breaks at one place whatever its dates are, where the page has it in two lines.
  const asks = (from: string | null, to: string) => gapSentence({ from, to, missing: null }, Date.UTC(2026, 11, 22)).replaceAll('\u00a0', ' ');
  expect(asks('2025-11-03 18:20:32', '2026-02-20 21:04:10')).toBe('Did you pull between Nov 3, 2025\nand Feb 20, 2026?');
  expect(asks('2026-03-03 14:05:01', '2026-03-03 18:19:59')).toBe('Did you pull between 14:05 and 18:20\non Mar 3?');
  expect(asks(null, '2026-03-03 09:00:00')).toBe('Did you pull before Mar 3?');
  const says = (missing: 'nothing' | 'something' | null) => gapSentence({ from: '2026-03-03 18:20:32', to: '2026-09-20 21:04:10', missing }, Date.UTC(2026, 11, 22)).replaceAll('\u00a0', ' ');
  expect(says(null)).toBe('Did you pull between Mar 3\nand Sep 20?');
  expect(says('nothing')).toBe('You said you made no pulls between Mar 3 and Sep 20.');
  expect(says('something')).toBe('Pulls between Mar 3 and Sep 20 are missing.');
});
