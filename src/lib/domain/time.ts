import type { Gap } from '../backend/types.gen';

// The games write times as "2026-11-24 18:00:00" on the clock of the account's server. Everything the window compares
// or counts down is turned into a moment (milliseconds since 1970) first, so no time zone can be forgotten on the way.

const HOUR = 3_600_000;
const MONTH_NAMES = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const MONTHS = MONTH_NAMES.map((name) => name.slice(0, 3));

/** The moment a server time stands for, on a server `timezone` hours ahead of UTC. */
export const toMoment = (serverTime: string, timezone: number): number => Date.parse(`${serverTime.replace(' ', 'T')}Z`) - timezone * HOUR;

/** The other way round: what the server's clock shows at a moment. */
export const toServerTime = (moment: number, timezone: number): string =>
  new Date(moment + timezone * HOUR).toISOString().slice(0, 19).replace('T', ' ');

/** "13 d 11 h 24 m". Never rounded up, so a banner is never said to last longer than it does. */
export function duration(ms: number): string {
  const minutes = Math.floor(Math.max(0, ms) / 60_000);
  if (minutes < 1) return 'under a minute';
  const d = Math.floor(minutes / 1440), h = Math.floor((minutes % 1440) / 60), m = minutes % 60;
  return [d && `${d} d`, (d || h) && `${h} h`, `${m} m`].filter(Boolean).join(' ');
}

/** "2026-12-15 15:00:00" as "Dec 15", without moving it to another time zone. */
export const dayLabel = (serverTime: string): string => `${MONTHS[Number(serverTime.slice(5, 7)) - 1]} ${Number(serverTime.slice(8, 10))}`;

/** "Dec 15, 2026", for a history that goes back more than a year. */
export const dateLabel = (serverTime: string): string => `${dayLabel(serverTime)}, ${serverTime.slice(0, 4)}`;

/** "2026-12" as "December 2026". */
export const monthLabel = (month: string): string => `${MONTH_NAMES[Number(month.slice(5, 7)) - 1]} ${month.slice(0, 4)}`;

/**
 * A time without saved pulls, by the days of the pulls around it: "between Mar 3 and Sep 20", "before Dec 15, 2025". It is told in
 * server time with its first and last second, and `from` is null for everything before `to`.
 */
export const gapWords = (gap: Pick<Gap, 'from' | 'to'>, now: number): string => gapLines(gap, now).join(' ');

/** The same in the lines a narrow place has it in. */
function gapLines({ from, to }: Pick<Gap, 'from' | 'to'>, now: number): string[] {
  const next = (serverTime: string, seconds: number) => toServerTime(toMoment(serverTime, 0) + seconds * 1000, 0);
  const year = (serverTime: string) => (Number(serverTime.slice(0, 4)) === new Date(now).getFullYear() ? '' : `, ${serverTime.slice(0, 4)}`);
  const day = (serverTime: string) => dayLabel(serverTime).replace(' ', '\u00a0'); // one word at the end of a line
  const until = next(to, 1), end = day(until) + year(until);
  if (from === null) return [`before ${end}`];
  const since = next(from, -1);
  if (since.slice(0, 10) === until.slice(0, 10)) return [`between ${since.slice(11, 16)} and ${until.slice(11, 16)}`, `on ${end}`];
  const sameYear = since.slice(0, 4) === until.slice(0, 4);
  return [`between ${day(since)}${sameYear ? '' : `, ${since.slice(0, 4)}`}`, `and ${day(until)}${sameYear ? year(until) : `, ${until.slice(0, 4)}`}`];
}

/** What is asked about such a time, and once it is answered what is said about it. The question can have a line break in it, which is a space in HTML. */
export function gapSentence(gap: Gap, now: number): string {
  if (gap.missing === null) return `Did you pull ${gapLines(gap, now).join('\n')}?`;
  const when = gapWords(gap, now);
  return gap.missing === 'nothing' ? `You said you made no pulls ${when}.` : `Pulls ${when} are missing.`;
}

/** A moment on this PC's own clock: "Jan 5, 03:59". */
export const momentLabel = (moment: number): string =>
  new Date(moment).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });

/** "just now", "5 min ago", "3 h ago", "12 d ago". */
export function ago(then: number, now: number): string {
  const minutes = Math.round((now - then) / 60_000);
  if (minutes < 1) return 'just now';
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  return hours < 48 ? `${hours} h ago` : `${Math.round(hours / 24)} d ago`;
}

/** "UTC+8", "UTC-5", "UTC". */
export const utcLabel = (timezone: number): string => (timezone === 0 ? 'UTC' : `UTC${timezone > 0 ? '+' : ''}${timezone}`);

/**
 * The server zone to count banners in before any account is saved: America (-5), Europe (+1) or Asia (+8), whichever
 * the PC's own zone is closest to. `offset` is hours ahead of UTC.
 */
export function likelyServerZone(offset = -new Date().getTimezoneOffset() / 60): number {
  return offset <= -3 ? -5 : offset < 5 ? 1 : 8;
}

/** The day a game catalog release was published, as people see its version: "2026.12.04". */
export function catalogLabel(generatedAt: string | null | undefined): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(generatedAt ?? '');
  return m ? `${m[1]}.${m[2]}.${m[3]}` : 'unknown date';
}
