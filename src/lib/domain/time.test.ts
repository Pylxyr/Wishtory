import { expect, test } from 'vitest';
import { ago, catalogLabel, dateLabel, dayLabel, duration, likelyServerZone, monthLabel, toMoment, toServerTime, utcLabel } from './time';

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

test('without an account the nearest server is assumed', () => {
  expect([-8, -5, -3, 0, 1, 3, 5.5, 8, 11].map((offset) => likelyServerZone(offset))).toEqual([-5, -5, -5, 1, 1, 1, 8, 8, 8]);
});
