import type { AppUpdate, GameId } from '../backend/types.gen';
import { FOLLOW_GAME } from '../domain/themes';
import { readStored, writeStored } from './storage';

/** Choices kept in the window's own storage. They are not wish data and never leave this PC. */
export interface Prefs {
  mode: 'system' | 'dark' | 'light';
  /** A theme's id from `domain/themes`, or "game" to follow the game on screen. */
  themeId: string;
  motion: boolean;
  /** Taller rows in lists. */
  comfortable: boolean;
  /** Which pulls History lists: only 5★, 4★ and up, or everything. */
  historyRank: 'five' | 'four' | 'all';
  groupByDay: boolean; newestFirst: boolean;
  /** What a list of pulls shows for each one. */
  pullView: 'icons_names' | 'names' | 'icons';
  /** The account last chosen in each game. */
  accountOf: Partial<Record<GameId, string>>;
  /** When each account ("game|uid") was last refreshed, in milliseconds. */
  lastRefresh: Record<string, number>;
  /** When the app last asked for a newer Wishtory, and what it was told. */
  appUpdateCheckedAt: number; appUpdate: AppUpdate | null;
  /** The catalog release a "waiting for review" notice was already shown for, so it is shown once. */
  reviewNoticeFor: number;
  /** Nicknames lived here before they moved into the database. They are moved at start, then this is empty. */
  aliases: Record<string, string>;
}

const DEFAULTS: Prefs = {
  mode: 'system', themeId: FOLLOW_GAME, motion: true, comfortable: false, historyRank: 'four', groupByDay: false, newestFirst: true,
  pullView: 'icons_names', accountOf: {}, lastRefresh: {}, appUpdateCheckedAt: 0, appUpdate: null, reviewNoticeFor: 0, aliases: {}
};
/** The words a choice can be; anything else in the storage is ignored. */
const CHOICES: Partial<Record<keyof Prefs, readonly unknown[]>> = {
  mode: ['system', 'dark', 'light'], historyRank: ['five', 'four', 'all'], pullView: ['icons_names', 'names', 'icons']
};

const KEY = 'wishtory.prefs.v1';
const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);

/** What was saved, with the default for everything missing, damaged or unknown. */
export function parsePrefs(saved: string | null): Prefs {
  let raw: unknown;
  try { raw = JSON.parse(saved ?? '{}'); } catch { raw = {}; }
  const prefs = structuredClone(DEFAULTS);
  if (!isRecord(raw)) return prefs;
  for (const key of Object.keys(DEFAULTS) as (keyof Prefs)[]) {
    const value = raw[key], usual = DEFAULTS[key];
    const fits = CHOICES[key]?.includes(value) ?? (usual === null || isRecord(usual) ? isRecord(value) : typeof value === typeof usual);
    if (fits) Object.assign(prefs, { [key]: value });
  }
  return prefs;
}

/** Read and assign fields directly, also with `bind:`. Every change is saved. */
export const prefs: Prefs = $state(parsePrefs(readStored(KEY)));

$effect.root(() => {
  $effect(() => writeStored(KEY, JSON.stringify(prefs)));
});

/** The key of an account in `lastRefresh`. */
export const accountKey = (a: { game: GameId; uid: string }): string => `${a.game}|${a.uid}`;

/** Drops what is remembered about accounts that were deleted: the ones given, or all of them. */
export function forgetAccounts(keys: readonly string[] | 'all'): void {
  const gone = (key: string) => keys === 'all' || keys.includes(key);
  for (const record of [prefs.lastRefresh, prefs.aliases]) for (const key of Object.keys(record)) if (gone(key)) delete record[key];
}
