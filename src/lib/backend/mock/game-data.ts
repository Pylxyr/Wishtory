// The real catalog, banners and rules of this repository, in the shape the Rust side answers with.
import bannerFile from '../../../../catalog/banners.json';
import catalogFile from '../../../../catalog/catalog.json';
import ruleFile from '../../../../catalog/rules.json';
import { poolOf } from '../../domain/banners';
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
  collab: 'Collaboration', collab_weapon: 'Collaboration Light Cone', bangboo: 'Bangboo', rescreening: 'Rescreening', reverberation: 'Reverberation'
};
/** The pool's name where there is little room, such as a table column. */
export const shortPoolLabel = (game: GameId, pool: PoolKey): string =>
  pool === 'weapon' && game !== 'genshin' ? (game === 'star_rail' ? 'Light Cone' : 'W-Engine') : SHORT[pool];

/** What a lost 50/50 gives. */
export const lossItems = (game: GameId, pool: PoolKey): CatalogItem[] =>
  rulesOf(game).standard[pool === 'weapon' ? 'weapon' : 'character'].ids.map((id) => findItem(game, id)).filter((i) => i !== undefined);

// ---- Banners ----

const GAME_OF: Record<string, GameId> = Object.fromEntries(GAMES.map((g) => [INFO[g].key, g]));

/**
 * The published schedule moved so that the morning of this day of it is now. On 2026-12-21 Star Rail has two character
 * banners in their last two days with the next phase announced; every "time left" is the same on every run.
 */
export function bannersAround(now: number, day: string): BannerEntry[] {
  const minutes = Math.round((now - toMoment(`${day} 09:36:00`, 8)) / 60_000);
  const move = (time: string) => toServerTime(toMoment(time, 0) + minutes * 60_000, 0);
  return (bannerFile.banners as (Omit<BannerEntry, 'game' | 'gacha_ids' | 'featured_4'> & { game: string; featured_4?: string[] })[]).flatMap((b) => {
    const entry: BannerEntry = { gacha_ids: [], ...b, featured_4: b.featured_4 ?? [], game: GAME_OF[b.game], start: move(b.start), end: move(b.end) };
    // The file joins Genshin's two parallel wishes into one entry. Two entries are the harder case for a page.
    if (b.id !== 'hk4e-character-2026-12-16') return [entry];
    return [{ ...entry, featured_5: [b.featured_5[0]] }, { ...entry, id: `${b.id}-2`, name: 'Ya-hoho! Compendium', featured_5: [b.featured_5[1]] }];
  });
}

/** The banners of a pool open at a server time. */
export const openAt = (banners: readonly BannerEntry[], game: GameId, pool: PoolKey, time: string): BannerEntry[] =>
  banners.filter((b) => b.game === game && poolOf(b) === pool && b.start <= time && time <= b.end);

/** Whether a game has a pool at a server time. Nothing says who is a beginner, so that pool counts as closed. */
export function isOpen(banners: readonly BannerEntry[], game: GameId, pool: PoolKey, time: string): boolean {
  if (pool === 'beginner') return false;
  const comesAndGoes = pool.startsWith('collab') || pool === 'rescreening' || pool === 'reverberation';
  return !comesAndGoes || openAt(banners, game, pool === 'collab_weapon' ? 'collab' : pool, time).length > 0;
}
