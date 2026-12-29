// The real catalog, banners and rules of this repository, in the shape the Rust side answers with.
import bannerFile from '../../../../catalog/banners.json';
import catalogFile from '../../../../catalog/catalog.json';
import ruleFile from '../../../../catalog/rules.json';
import { GAMES, INFO } from '../../domain/games';
import { toMoment, toServerTime } from '../../domain/time';
import type { BannerEntry, CatalogItem, GameCatalog, GameId, ItemKind, PoolKey } from '../types.gen';

export const catalog = catalogFile as unknown as GameCatalog;

const byGame = (game: GameId) => catalog.items.filter((i) => i.game === INFO[game].key);
const itemsOf = Object.fromEntries(GAMES.map((g) => [g, byGame(g)])) as Record<GameId, CatalogItem[]>;
const indexOf = Object.fromEntries(GAMES.map((g) => [g, new Map(itemsOf[g].map((i) => [i.id, i]))])) as Record<GameId, Map<string, CatalogItem>>;

export const itemKind = (item: CatalogItem): ItemKind => (item.kind === 'character' ? 'character' : item.kind === 'bangboo' ? 'bangboo' : 'weapon');
export const findItem = (game: GameId, id: string): CatalogItem | undefined => indexOf[game].get(id);
export const itemsWhere = (game: GameId, rank: number, character?: boolean): CatalogItem[] =>
  itemsOf[game].filter((i) => i.rarity === rank && (character === undefined || (i.kind === 'character') === character));

/** The catalog does not have the Bangboo, so they come without an id or a picture, as everything newer than it does. */
const bangboo = Object.entries({ 5: ['Sharkboo', 'Butler', 'Plugboo', 'Safety', 'Rocketboo'], 4: ['Penguinboo', 'Luckyboo', 'Paperboo', 'Cryboo', 'Magnetiboo'] })
  .flatMap(([rarity, names]) => names.map((name): CatalogItem => ({ ...itemsOf.zenless[0], id: '', name, kind: 'bangboo', rarity: Number(rarity), aliases: [] })));
/** What the 4★ of a pool can be. */
export const fourStars = (game: GameId, pool: PoolKey, character: boolean): CatalogItem[] =>
  (pool === 'bangboo' ? bangboo.filter((i) => i.rarity === 4) : itemsWhere(game, 4, character));

// ---- Pools ----

interface RuleFile { games: Record<string, { banners: { key: PoolKey; label: string; hard: number; soft?: number; odds?: number }[]; standard: Record<'character' | 'weapon', { ids: string[] }> }> }
const rulesOf = (game: GameId) => (ruleFile as unknown as RuleFile).games[INFO[game].key];

export interface PoolRules {
  key: PoolKey; label: string; hard: number; soft: number | null;
  /** Chance in percent that a 5★ is the featured one; null for a pool without a featured item. */
  odds: number | null;
  /** Chance of a 5★ on pull 1, 2, … hard, and the average share of pulls that gives. */
  rates: number[]; overall: number;
}

/** The published rates: a flat chance, and what it comes to per pull once soft pity is counted in. */
function published(game: GameId, pool: PoolKey): [base: number, overall: number] {
  if (pool !== 'weapon' && pool !== 'collab_weapon' && pool !== 'reverberation' && pool !== 'bangboo') return [0.006, 0.016];
  return game === 'genshin' ? [0.007, 0.0185] : game === 'star_rail' ? [0.008, 0.0187] : [0.01, 0.02];
}

/** The curve whose average is the published one: flat until soft pity, then rising by the same step on every pull. */
function curve(base: number, overall: number, soft: number | null, hard: number): number[] {
  const rates = (step: number) => Array.from({ length: hard }, (_, i) => (i + 1 === hard ? 1 : Math.min(1, base + Math.max(0, i + 2 - (soft ?? hard)) * step)));
  const average = (list: number[]) => {
    let pulls = 0, still = 1;
    for (const r of list) { pulls += still; still *= 1 - r; }
    return 1 / pulls;
  };
  let low = 0, high = 1;
  for (let i = 0; i < 40; i++) {
    const mid = (low + high) / 2;
    if (average(rates(mid)) < overall) low = mid; else high = mid;
  }
  return rates(soft == null ? 0 : low);
}

export const pools = Object.fromEntries(GAMES.map((game) => [game, rulesOf(game).banners.map((r, _, all): PoolRules => {
  const [base, overall] = published(game, r.key);
  // Collaboration warps have the odds of the ordinary ones, which the rules file leaves out.
  const { soft = null, odds = null } = r.key.startsWith('collab') ? all.find((o) => o.key === (r.key === 'collab' ? 'character' : 'weapon'))! : r;
  return { key: r.key, label: r.label, hard: r.hard, soft, odds: game === 'genshin' && r.key === 'character' ? 55 : odds, rates: curve(base, overall, soft, r.hard), overall };
})])) as Record<GameId, PoolRules[]>;

const SHORT: Record<PoolKey, string> = {
  character: 'Character', weapon: 'Weapon', standard: 'Standard', chronicled: 'Chronicled', beginner: "Beginners'",
  collab: 'Collab Character', collab_weapon: 'Collab Light Cone', bangboo: 'Bangboo', rescreening: 'Rescreening', reverberation: 'Reverberation'
};
const SHORT_IN: Record<GameId, Partial<typeof SHORT>> = {
  genshin: {}, star_rail: { weapon: 'Light Cone', standard: 'Stellar', beginner: 'Departure' }, zenless: { character: 'Exclusive', weapon: 'W-Engine' }
};
/** The pool's name where there is little room, such as a table column. */
export const shortPoolLabel = (game: GameId, pool: PoolKey): string => SHORT_IN[game][pool] ?? SHORT[pool];

/** Whether the 5★ of a pool are characters. */
export const givesCharacters = (pool: PoolKey): boolean => !['weapon', 'collab_weapon', 'reverberation', 'bangboo'].includes(pool);

/** What a lost 50/50 gives, or any 5★ of a pool in which nothing is featured. */
export const lossItems = (game: GameId, pool: PoolKey): CatalogItem[] => (pool === 'bangboo' ? bangboo.filter((i) => i.rarity === 5)
  : rulesOf(game).standard[givesCharacters(pool) ? 'character' : 'weapon'].ids.map((id) => findItem(game, id)).filter((i) => i !== undefined));

// ---- Banners ----

const GAME_OF: Record<string, GameId> = Object.fromEntries(GAMES.map((g) => [INFO[g].key, g]));

/** A banner with its times as they are published: on the clock of each server, or at one instant for all (then in UTC+8). */
export interface PublishedBanner extends BannerEntry { atOnce: { start: boolean; end: boolean } }
type InFile = Omit<BannerEntry, 'game' | 'gacha_ids' | 'featured_4' | 'end'> & { game: string; end: string; featured_4?: string[] };
/** The file has to give every banner an end; one from this year on says that nobody has named one. */
const NO_END = '2099';

/** Zenless rerun periods are published under the character and weapon pools and told apart by their id only. */
const poolOf = ({ id, pool }: Pick<BannerEntry, 'id' | 'pool'>): PoolKey =>
  id.endsWith('-rescreening') ? 'rescreening' : id.endsWith('-reverberation') ? 'reverberation' : pool;

/**
 * The published schedule moved so that the morning of this day of it is now. On 2026-12-21 Star Rail has two character
 * banners in their last two days with the next phase announced; every "time left" is the same on every run.
 */
export function bannersAround(now: number, day: string): PublishedBanner[] {
  const minutes = Math.round((now - toMoment(`${day} 09:36:00`, 8)) / 60_000);
  const move = (time: string) => toServerTime(toMoment(time, 0) + minutes * 60_000, 0);
  return (bannerFile.banners as InFile[]).flatMap((b) => {
    const entry: PublishedBanner = {
      gacha_ids: [], ...b, pool: poolOf(b), featured_4: b.featured_4 ?? [], game: GAME_OF[b.game], start: move(b.start), end: b.end >= NO_END ? null : move(b.end),
      // A version of Star Rail opens everywhere at the same instant.
      atOnce: { start: b.game === 'hkrpg' && b.start.endsWith('11:00:00'), end: b.game === 'hkrpg' && b.end.endsWith('10:59:59') }
    };
    // The file joins Genshin's two parallel wishes into one entry. Two entries are the harder case for a page.
    if (b.id !== 'hk4e-character-2026-12-16') return [entry];
    return [{ ...entry, featured_5: [b.featured_5[0]] }, { ...entry, id: `${b.id}-2`, name: 'Ya-hoho! Compendium', featured_5: [b.featured_5[1]] }];
  });
}

/** The banners of one game as the Rust side sends them: with the moments they open and close on a server, in UTC. */
export function bannersFor(banners: readonly PublishedBanner[], game: GameId, timezone: number): BannerEntry[] {
  const moment = (time: string, atOnce: boolean) => `${new Date(toMoment(time, atOnce ? 8 : timezone)).toISOString().slice(0, 19)}Z`;
  return banners.filter((b) => b.game === game).map(({ atOnce, ...b }) => ({ ...b, start: moment(b.start, atOnce.start), end: b.end === null ? null : moment(b.end, atOnce.end) }));
}

/** The banners of a pool open at a server time. */
export const openAt = (banners: readonly BannerEntry[], game: GameId, pool: PoolKey, time: string): BannerEntry[] =>
  banners.filter((b) => b.game === game && b.pool === pool && b.start <= time && (b.end === null || time <= b.end));

/** Whether a game has a pool at a server time. Nothing says who is a beginner, so that pool counts as closed. */
export function isOpen(banners: readonly BannerEntry[], game: GameId, pool: PoolKey, time: string): boolean {
  if (pool === 'beginner') return false;
  const comesAndGoes = pool.startsWith('collab') || pool === 'rescreening' || pool === 'reverberation';
  return !comesAndGoes || openAt(banners, game, pool === 'collab_weapon' ? 'collab' : pool, time).length > 0;
}
