import type { BannerEntry, BannerPity, CatalogItem, GameId, BannerList } from './types';
import { dayLabel, remaining, serverNow, timeLeft } from './gameinfo';

/** One banner running in a pool, with the 5★ it features: a card shows each banner as its own group. */
/** `end` is null when nobody has named one. */
export interface BannerGroup { id: string; name: string; start: string; end: string | null; fives: CatalogItem[] }

/** One pity pool as a card: the banner running in it now (if any) together with the account's pity in it. */
export interface PoolCard {
  key: string;
  label: string;
  /** A weapon, Light Cone or W-Engine pool: its art is an object, not a portrait. */
  weapon: boolean;
  /** The banners running now in this pool, each with its own featured 5★ (empty for a permanent pool). */
  banners: BannerGroup[];
  /** Featured 5★ and 4★ of all of them together. */
  fives: CatalogItem[];
  fours: CatalogItem[];
  /** The featured 5★ by name, or the banner's own name when the catalog does not know them. */
  title: string;
  /** The same names one by one: the card writes each on its own line. */
  names: string[];
  /** The soonest-ending running banner's own name; empty for a permanent pool. */
  caption: string;
  start: string;
  /** Null when nobody has named one; then nothing is said about it. */
  end: string | null;
  left: string;
  /** Share of the window still ahead (0 to 1). */
  ahead: number;
  live: boolean;
  /** Always present: a pool nobody pulled in yet (a collaboration banner just opened) shows zero. */
  pity: BannerPity;
  /** True when `pity` is that zero stand-in rather than the core's figures. */
  empty: boolean;
}

export interface Upcoming { key: string; start: string; end: string | null; label: string; names: string }

const order = (pool: string) => (pool === 'character' ? 0 : pool === 'weapon' ? 1 : 2);
const isWeapon = (key: string) => key.includes('weapon') || key === 'reverberation';

/** The pity-engine key a banner entry belongs to (rerun periods are told apart by their id). */
export function pityKey(b: BannerEntry): string {
  if (b.id.endsWith('-rescreening')) return 'rescreening';
  if (b.id.endsWith('-reverberation')) return 'reverberation';
  return b.pool;
}

/** The soonest end first, and what has none last. */
const byEnd = (a: BannerEntry, b: BannerEntry) => (a.end === null ? 1 : b.end === null ? -1 : a.end.localeCompare(b.end));

/** Every name, never a "+N": a reader should not have to guess who the extra ones are. */
const names = (items: CatalogItem[]) => items.map((i) => i.name).join(' · ');

function zero(key: string, label: string): BannerPity {
  return {
    banner: key, label, pity: 0, hard_pity: isWeapon(key) ? 80 : 90, soft_pity: null, guaranteed: null, guarantee_odds: null, total: 0,
    five_stars: 0, four_stars: 0, avg_five_pity: null, avg_four_pity: null, recent_fives: [], recent_fours: []
  };
}

type Find = (g: string, id: string) => CatalogItem | undefined;
const unique = (items: (CatalogItem | undefined)[]) => [...new Map(items.filter((x): x is CatalogItem => !!x).map((i) => [i.id, i])).values()];

/**
 * The cards of one game: one per pool with a banner running now, then one per other pool the account has pulls in.
 * `upcoming` lists announced banners that have not started, nearest first.
 */
export function poolCards(
  list: BannerList | null, game: GameId, tz: number, find: Find, gkey: string, pity: BannerPity[], labels: Map<string, string>
): { live: PoolCard[]; rest: PoolCard[]; upcoming: Upcoming[] } {
  if (!list) return { live: [], rest: [], upcoming: [] };
  const now = serverNow(tz);
  const mine = list.banners.filter((b) => b.game === game);
  const running = mine.filter((b) => b.start <= now && (b.end === null || now <= b.end)).sort((a, b) => order(a.pool) - order(b.pool) || byEnd(a, b));
  const groups = new Map<string, BannerEntry[]>();
  for (const b of running) groups.set(pityKey(b), [...(groups.get(pityKey(b)) ?? []), b]);

  const live: PoolCard[] = [...groups].map(([key, banners]) => {
    const first = banners[0];
    const fives = unique(banners.flatMap((b) => b.featured_5.map((id) => find(gkey, id))));
    const p = pity.find((x) => x.banner === key);
    const label = p?.label ?? labels.get(key) ?? key;
    return {
      key, label, weapon: isWeapon(key), banners: banners.map((b) => ({ id: b.id, name: b.name, start: b.start, end: b.end, fives: unique(b.featured_5.map((id) => find(gkey, id))) })), fives, fours: unique(banners.flatMap((b) => b.featured_4.map((id) => find(gkey, id)))),
      title: names(fives) || first.name, names: fives.length ? fives.map((f) => f.name) : [first.name], caption: first.name === names(fives) ? '' : first.name,
      start: first.start, end: first.end, left: first.end === null ? '' : timeLeft(first.end, now), ahead: first.end === null ? 0 : remaining(first.start, first.end, now),
      live: true, pity: p ?? zero(key, label), empty: !p
    };
  });
  const rest: PoolCard[] = pity.filter((p) => !groups.has(p.banner)).map((p) => ({
    key: p.banner, label: p.label, weapon: isWeapon(p.banner), banners: [], fives: [], fours: [], title: p.label, names: [p.label], caption: '', start: '', end: '', left: '', ahead: 0,
    live: false, pity: p, empty: false
  }));

  const seen = new Set<string>();
  const upcoming: Upcoming[] = [];
  for (const b of mine.filter((x) => x.start > now).sort((a, b) => a.start.localeCompare(b.start) || order(a.pool) - order(b.pool))) {
    const key = pityKey(b);
    const id = `${key}|${b.start}`;
    if (seen.has(id)) continue; // two banners of one pool starting together are one line
    seen.add(id);
    const feats = unique(mine.filter((x) => pityKey(x) === key && x.start === b.start).flatMap((x) => x.featured_5.map((i) => find(gkey, i))));
    upcoming.push({ key, start: b.start, end: b.end, label: labels.get(key) ?? key, names: names(feats) || b.name });
  }
  return { live, rest, upcoming: upcoming.slice(0, 3) };
}
