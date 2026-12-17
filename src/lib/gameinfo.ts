import type { GameId } from './types';

/** Words that differ per game, in one place so every screen says "S-rank" for Zenless and "5★" elsewhere. */
export interface GameInfo {
  id: GameId; key: 'hk4e' | 'hkrpg' | 'nap'; name: string; short: string; abbr: string; howTo: string; historyPage: string;
  r5: string; r4: string; fives: string; currency: string; pullCost: number; themeId: string; liveTitle: string; bannersTitle: string;
}

export const INFO: Record<GameId, GameInfo> = {
  genshin: {
    id: 'genshin', key: 'hk4e', name: 'Genshin Impact', short: 'Genshin', abbr: 'GI',
    howTo: 'Open the Paimon menu, then Wish, then History, and flick through a banner tab.', historyPage: 'Wish → History',
    r5: '5★', r4: '4★', fives: 'five-stars', currency: 'Primogems', pullCost: 160, themeId: 'teyvat',
    liveTitle: 'Wishing now', bannersTitle: 'Your wishes'
  },
  star_rail: {
    id: 'star_rail', key: 'hkrpg', name: 'Honkai: Star Rail', short: 'Star Rail', abbr: 'HSR',
    howTo: 'Open Warp → Records (Warp History) and let the list load.', historyPage: 'Warp → Records',
    r5: '5★', r4: '4★', fives: 'five-stars', currency: 'Stellar Jade', pullCost: 160, themeId: 'astral',
    liveTitle: 'Now boarding', bannersTitle: 'Warp route'
  },
  zenless: {
    id: 'zenless', key: 'nap', name: 'Zenless Zone Zero', short: 'Zenless Zone Zero', abbr: 'ZZZ',
    howTo: 'Open Signal Search → History and let the list load.', historyPage: 'Signal Search → History',
    r5: 'S-rank', r4: 'A-rank', fives: 'S-rank pulls', currency: 'Polychromes', pullCost: 160, themeId: 'eridu',
    liveTitle: 'On air', bannersTitle: 'Channels'
  }
};

export const gameFromKey = (key: string): GameId | null => (Object.values(INFO).find((i) => i.key === key)?.id ?? null);
export const rankLabel = (g: GameId, rank: number) => (rank === 5 ? INFO[g].r5 : rank === 4 ? INFO[g].r4 : g === 'zenless' ? 'B-rank' : '3★');
export const utcLabel = (h: number) => `UTC${h >= 0 ? '+' : ''}${h}`;
export const groupDigits = (n: number) => n.toLocaleString('en-US');
export const plural = (n: number, w: string, many?: string) => `${groupDigits(n)} ${n === 1 ? w : (many ?? w + 's')}`;

/**
 * The label people see for a game catalog release: the day it was published (UTC), like "2026.12.04".
 * The release counters (the manifest's and each feed's) stay internal: apps compare them to decide what is
 * newer, so they only ever go up, and they say nothing a person can use.
 */
export function catalogLabel(generatedAt: string | null | undefined): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(generatedAt ?? '');
  return m ? `${m[1]}.${m[2]}.${m[3]}` : 'unknown date';
}

export function ago(then: number, now = Date.now()): string {
  const s = Math.round((now - then) / 1000);
  if (s < 45) return 'just now';
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min ago`;
  const h = Math.round(m / 60);
  if (h < 48) return `${h} h ago`;
  return `${Math.round(h / 24)} d ago`;
}

/** "2026-11-24 18:00:00" is server-local; compare as plain strings against another server-local time. */
export const shortDate = (t: string) => t.slice(0, 10);
const stamp = (t: string) => Date.parse(t.replace(' ', 'T') + 'Z');
/** Time left as a person reads a clock: "26 d 4 h", and whole hours once under two days ("37 h"). Never rounded up. */
export function timeLeft(end: string, nowLocal: string): string {
  const hours = Math.max(0, Math.floor((stamp(end) - stamp(nowLocal)) / 3_600_000));
  return hours < 48 ? `${hours} h` : `${Math.floor(hours / 24)} d ${hours % 24} h`;
}
/** How much of a banner's window is still ahead, 0 to 1. */
export function remaining(start: string, end: string, nowLocal: string): number {
  const span = stamp(end) - stamp(start);
  return span > 0 ? Math.min(1, Math.max(0, (stamp(end) - stamp(nowLocal)) / span)) : 0;
}
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
/** "2026-12-15 15:00:00" as "Dec 15". */
export const dayLabel = (t: string) => `${MONTHS[Number(t.slice(5, 7)) - 1]} ${Number(t.slice(8, 10))}`;
export const serverNow = (tz: number) => new Date(Date.now() + tz * 3_600_000).toISOString().slice(0, 19).replace('T', ' ');
