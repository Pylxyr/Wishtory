import type { AppUpdate, GameId, PoolKey } from '../backend/types.gen';
import type { CollectionChoice } from '../domain/collection';
import { FOLLOW_GAME } from '../domain/themes';
import { readStored, writeStored } from './storage';

/** The most pulls anybody can say they have saved up. */
export const MOST_PULLS = 9999;

/** Choices kept in the window's own storage. They are not wish data and never leave this PC. */
export interface Prefs {
  mode: 'system' | 'dark' | 'light';
  /** A theme's id from `domain/themes`, or "game" to follow the game on screen. */
  themeId: string;
  motion: boolean;
  /** Which pulls History lists: only 5★, 4★ and up, or everything. */
  historyRank: 'five' | 'four' | 'all';
  /** What comes first on the wall of Collection. */
  collectionSort: CollectionChoice['sort'];
  /** The account last chosen in each game. */
  accountOf: Partial<Record<GameId, string>>;
  /** The pool last looked at in each game. Check that the game still has it. */
  poolOf: Partial<Record<GameId, PoolKey>>;
  /** How many pulls each account ("game|uid", see `accountKey`) could make now, as the person typed it in: tickets and currency. */
  pullsToSpend: Record<string, number>;
  /** When each account was last refreshed, in milliseconds. */
  lastRefresh: Record<string, number>;
  /** When the app last asked for a newer Wishtory, and what it was told. */
  appUpdateCheckedAt: number; appUpdate: AppUpdate | null;
  /** The catalog release a "waiting for review" notice was already shown for, so it is shown once. */
  reviewNoticeFor: number;
  /** Nicknames lived here before they moved into the database. They are moved at start, then this is empty. */
  aliases: Record<string, string>;
}

const DEFAULTS: Prefs = {
  mode: 'system', themeId: FOLLOW_GAME, motion: true, historyRank: 'four', collectionSort: 'newest',
  accountOf: {}, poolOf: {}, pullsToSpend: {}, lastRefresh: {}, appUpdateCheckedAt: 0, appUpdate: null, reviewNoticeFor: 0, aliases: {}
};

type Fits = (value: unknown) => boolean;
const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);
const isText: Fits = (v) => typeof v === 'string';
const isYesNo: Fits = (v) => typeof v === 'boolean';
const oneOf = (...words: readonly unknown[]): Fits => (v) => words.includes(v);
const isUpdate: Fits = (v) => isRecord(v) && isText(v.current) && isText(v.latest) && isText(v.url) && isText(v.published_at) && isYesNo(v.available) && isYesNo(v.prerelease);

/** What a value has to be where its type alone does not say it. Anything else in the storage is ignored. */
const VALUES: Partial<Record<keyof Prefs, Fits>> = { mode: oneOf('system', 'dark', 'light'), historyRank: oneOf('five', 'four', 'all'), collectionSort: oneOf('newest', 'copies', 'name'), appUpdate: isUpdate };
/** What each entry of a record has to be; a damaged one is dropped by itself. */
const ENTRIES: Partial<Record<keyof Prefs, Fits>> = {
  accountOf: isText, poolOf: isText, aliases: isText,
  pullsToSpend: (v) => Number.isInteger(v) && Number(v) >= 0 && Number(v) <= MOST_PULLS,
  lastRefresh: (v) => Number.isFinite(v) && Number(v) >= 0
};

const KEY = 'wishtory.prefs.v1';

/** What was saved, with the default for everything missing, damaged or unknown. */
export function parsePrefs(saved: string | null): Prefs {
  let raw: unknown;
  try { raw = JSON.parse(saved ?? '{}'); } catch { raw = {}; }
  const prefs = structuredClone(DEFAULTS);
  if (!isRecord(raw)) return prefs;
  for (const key of Object.keys(DEFAULTS) as (keyof Prefs)[]) {
    const value = raw[key], entry = ENTRIES[key];
    if (entry) Object.assign(prefs, { [key]: Object.fromEntries(Object.entries(isRecord(value) ? value : {}).filter(([, v]) => entry(v))) });
    else if (VALUES[key]?.(value) ?? typeof value === typeof DEFAULTS[key]) Object.assign(prefs, { [key]: value });
  }
  return prefs;
}

/** Read and assign fields directly, also with `bind:`. Every change is saved. */
export const prefs: Prefs = $state(parsePrefs(readStored(KEY)));

$effect.root(() => {
  $effect(() => writeStored(KEY, JSON.stringify(prefs)));
});

/** The key of an account in `lastRefresh` and `pullsToSpend`. */
export const accountKey = (a: { game: GameId; uid: string }): string => `${a.game}|${a.uid}`;

/** Drops what is remembered about accounts that were deleted: the ones given, or all of them. */
export function forgetAccounts(keys: readonly string[] | 'all'): void {
  const gone = (key: string) => keys === 'all' || keys.includes(key);
  for (const record of [prefs.lastRefresh, prefs.pullsToSpend, prefs.aliases]) for (const key of Object.keys(record)) if (gone(key)) delete record[key];
}
