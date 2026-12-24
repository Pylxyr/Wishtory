import type { GameId, PoolKey } from '../backend/types.gen';
import type { TimedBanner } from './banners';

/** A featured 5★ with the banner that brings it. */
export interface Featured { id: string; banner: TimedBanner }

/** What stands on the stage of one pool. */
export interface Stage {
  pool: PoolKey;
  /** Every featured 5★ of every banner of the pool that runs now: the banner that ends soonest first. */
  featured: Featured[];
  /** The rate-up 4★ of the same banners, each once. */
  fours: string[];
  /** When the first of the banners ends; null without one. */
  ends: number | null;
  /** Whether all of them end together, so that saying it once is enough. */
  sameEnd: boolean;
  /** What opens next in this pool: every announced banner that starts at the nearest moment. */
  next: TimedBanner[];
}

/**
 * One stage for every pool, in the order the pools are given in. `running` and `upcoming` are sorted the way `runningAt` and
 * `upcomingAt` sort them.
 */
export function stagesOf(pools: readonly { pool: PoolKey }[], running: readonly TimedBanner[], upcoming: readonly TimedBanner[]): Stage[] {
  return pools.map(({ pool }) => {
    const banners = running.filter((b) => b.pool === pool);
    const announced = upcoming.filter((b) => b.pool === pool);
    const featured = new Map<string, Featured>();
    for (const banner of banners) for (const id of banner.featured5) if (!featured.has(id)) featured.set(id, { id, banner });
    return {
      pool, featured: [...featured.values()], fours: [...new Set(banners.flatMap((b) => b.featured4))],
      ends: banners.length ? Math.min(...banners.map((b) => b.end)) : null, sameEnd: banners.every((b) => b.end === banners[0].end),
      next: announced.filter((b) => b.start === announced[0].start)
    };
  });
}

/** Pools that never close. The others are open only while something runs in them. */
export const alwaysOpen = (pool: PoolKey): boolean => pool === 'standard' || pool === 'bangboo';

/** The pools a game has at the moment, for somebody whose own are not known: without an account, or until they are loaded. */
export function openPools<P extends { key: PoolKey }>(pools: readonly P[], running: readonly TimedBanner[]): P[] {
  const comesAndGoes = (pool: PoolKey) => pool.startsWith('collab') || pool === 'rescreening' || pool === 'reverberation';
  return pools.filter(({ key }) => key !== 'beginner' && (!comesAndGoes(key) || running.some((b) => b.pool === key)));
}

/** The faces of one banner: which one of the stage's is the first, and how many there are. They always stand together. */
export interface Group { banner: TimedBanner; from: number; count: number }

export function groupsOf(featured: readonly Featured[]): Group[] {
  const groups: Group[] = [];
  featured.forEach(({ banner }, from) => {
    const last = groups.at(-1);
    if (last?.banner === banner) last.count++; else groups.push({ banner, from, count: 1 });
  });
  return groups;
}

/** What a stage has to show: how many faces, and of what sort. A painting brings its scenery, a cutout only the figure. */
export interface Cast { faces: number; kind: 'character' | 'cutout' | 'weapon' }

const THINGS: readonly PoolKey[] = ['weapon', 'collab_weapon', 'reverberation', 'bangboo'];
/** Without a banner a stage shows one face: the last one that came out of the pool. */
export const castOf = (game: GameId, { pool, featured }: Pick<Stage, 'pool' | 'featured'>): Cast =>
  ({ faces: Math.max(1, featured.length), kind: THINGS.includes(pool) ? 'weapon' : game === 'zenless' ? 'cutout' : 'character' });

/** How wide one face stands on a stage that is 1 high: enough to be large, and for its neighbour not to reach its figure. */
const FACE = { character: 0.8, cutout: 0.6, weapon: 0.5 };
/** The dial with its words, and the least it takes to read them. */
const DIAL = 0.5, DIAL_LEAST = 15, DIAL_MOST = 36;
/** The share of the height that the art has where the dial stands under it, and the least width for a dial with its words. */
const ASIDE_ART = 0.52, ASIDE_LEAST = 30;
/** In rem: lower than this, an upright stage has no room for both. */
const ASIDE_HEIGHT = 36;

/**
 * The width a stage takes to look right at a height, both in `rem`; also its share of a row of stages. The chosen one has its
 * dial beside the art. One that stands `aside` is upright, with a smaller dial under smaller art.
 */
export const roomOf = ({ faces, kind }: Cast, height: number, aside = false): number => (aside
  ? Math.max(ASIDE_LEAST, faces * FACE[kind] * ASIDE_ART * height)
  : faces * FACE[kind] * height + Math.min(DIAL_MOST, Math.max(DIAL_LEAST, DIAL * height)));

/**
 * Which stages stand side by side: the chosen one first, then the ones after it in the strip for as long as all of them have
 * the room to look right. The chosen one is there however little room there is. `room` is in `rem`.
 */
export function beside(stages: readonly Cast[], chosen: number, room: { width: number; height: number }): number[] {
  const row = [chosen];
  let left = room.width - roomOf(stages[chosen], room.height);
  for (let i = 1; i < stages.length && room.height >= ASIDE_HEIGHT; i++) {
    const next = (chosen + i) % stages.length;
    left -= roomOf(stages[next], room.height, true);
    if (left < 0) break;
    row.push(next);
  }
  return row;
}
