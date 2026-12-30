import type { GameId, PoolKey } from '../backend/types.gen';
import type { TimedBanner } from './banners';

/** A featured 5★ with the banner that brings it. */
export interface Featured { id: string; banner: TimedBanner }

/** The catalog has no banners for the Light Cone warp of a collaboration, which is open whenever that of the characters is. */
const opensWith = (pool: PoolKey): PoolKey => (pool === 'collab_weapon' ? 'collab' : pool);

/** What stands on the stage of one pool. */
export interface Stage {
  pool: PoolKey;
  /** Every featured 5★ of every banner of the pool that runs now: the banner that ends soonest first. */
  featured: Featured[];
  /** The rate-up 4★ of the same banners, each once. */
  fours: string[];
  /** Whether something runs in the pool now, known by name or not. */
  runs: boolean;
  /** When the first of the banners ends; null when none has a known end, so ask `runs` whether there is one. */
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
      runs: running.some((b) => b.pool === opensWith(pool)), ends: banners.length ? banners[0].end : null, sameEnd: banners.every((b) => b.end === banners[0].end),
      next: announced.filter((b) => b.start === announced[0].start)
    };
  });
}

/** Pools that never close. The others are open only while something runs in them. */
export const alwaysOpen = (pool: PoolKey): boolean => pool === 'standard' || pool === 'bangboo';

/**
 * The pools a game has at the moment, for somebody whose own are not known: without an account, or until they are loaded. As long
 * as `running` is not known either (null), what is there most of the time stands there already, so that nothing moves for it.
 */
export function openPools<P extends { key: PoolKey }>(pools: readonly P[], running: readonly TimedBanner[] | null): P[] {
  const isCollab = (pool: PoolKey) => opensWith(pool) === 'collab';
  const comesAndGoes = (pool: PoolKey) => isCollab(pool) || pool === 'rescreening' || pool === 'reverberation';
  const isOn = (pool: PoolKey) => (running ? running.some((b) => b.pool === opensWith(pool)) : isCollab(pool));
  return pools.filter(({ key }) => key !== 'beginner' && (!comesAndGoes(key) || isOn(key)));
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

/**
 * What can stand on a stage. `wide`: how wide one stands on a stage that is 1 high, enough to be large, and for its neighbour not to
 * reach its figure. `tall`: how many times as high as its place is wide it gets in an upright window. `thing`: a weapon, and nobody.
 */
const KINDS = {
  /** A painting, which brings its scenery. */
  character: { wide: 0.8, tall: 1.8, thing: false },
  /** A figure cut out along its outline. */
  cutout: { wide: 0.6, tall: 1.35, thing: false },
  /** Slender, and stands. */
  weapon: { wide: 0.5, tall: 1.3, thing: true },
  /** A light cone, which has a frame of its own and hangs. */
  framed: { wide: 0.5, tall: 1.3, thing: true },
  /** A W-Engine, which is round. One whose picture is small stands in front of a square print of itself. */
  print: { wide: 0.7, tall: 1.3, thing: true }
};
type Kind = keyof typeof KINDS;
const KINDS_OF: Record<GameId, { person: Kind; thing: Kind }> = {
  genshin: { person: 'character', thing: 'weapon' }, star_rail: { person: 'character', thing: 'framed' }, zenless: { person: 'cutout', thing: 'print' }
};
const THINGS: readonly PoolKey[] = ['weapon', 'collab_weapon', 'reverberation', 'bangboo'];

/** What a stage has to show. */
export interface Cast {
  kind: Kind;
  /** How many faces each banner brings; without one a stage shows one face. */
  banners: number[];
  /** Nobody is on and nobody ever came. */
  bare: boolean;
}
/** Without a banner a stage shows the last one that came out of the pool, if `came` says that there is one. */
export const castOf = (game: GameId, { pool, featured }: Pick<Stage, 'pool' | 'featured'>, came = true): Cast => ({
  kind: KINDS_OF[game][THINGS.includes(pool) ? 'thing' : 'person'],
  banners: featured.length ? groupsOf(featured).map((group) => group.count) : [1], bare: !featured.length && !came
});
const facesOf = ({ banners }: Cast): number => banners.reduce((all, count) => all + count, 0);
export const isThing = ({ kind }: Cast): boolean => KINDS[kind].thing;

/** The dial with its words, and the least it takes to read them. */
const DIAL = 0.5, DIAL_LEAST = 15, DIAL_MOST = 36;
/** The share of the height that the art has where the dial stands under it, and the least width for a dial with its words. */
const ASIDE_ART = 0.52, ASIDE_LEAST = 30;
/** In rem: lower than this, an upright stage has no room for both. */
const ASIDE_HEIGHT = 36;
/** A stage less wide than this many times its height has the dial under the art (`PoolStage`). The chosen one keeps it beside. */
const DIAL_BESIDE = 1.25;

/**
 * The width a stage takes to look right at a height, both in `rem`; also its share of a row of stages. The chosen one has its
 * dial beside the art. One that stands `aside` is upright, with a smaller dial under smaller art.
 */
export function roomOf(cast: Cast, { height, aside = false }: { height: number; aside?: boolean }): number {
  const art = facesOf(cast) * KINDS[cast.kind].wide * height;
  return aside ? Math.max(ASIDE_LEAST, ASIDE_ART * art) : Math.max(DIAL_BESIDE * height, art + Math.min(DIAL_MOST, Math.max(DIAL_LEAST, DIAL * height)));
}

/** The chosen stage first, then the ones after it in the strip that have something to show, for as long as there is room left for them. */
function andNext(stages: readonly Cast[], chosen: number, left: number, need: (stage: Cast) => number): number[] {
  const row = [chosen];
  for (let i = 1; i < stages.length; i++) {
    const next = (chosen + i) % stages.length;
    if (stages[next].bare) continue;
    left -= need(stages[next]);
    if (left < 0) break;
    row.push(next);
  }
  return row;
}

/**
 * Which stages stand side by side: as many as have the room to look right. The chosen one is there however little room there
 * is. `room` is in `rem`.
 */
export const beside = (stages: readonly Cast[], chosen: number, { width, height }: { width: number; height: number }): number[] =>
  (height < ASIDE_HEIGHT ? [chosen] : andNext(stages, chosen, width - roomOf(stages[chosen], { height }), (stage) => roomOf(stage, { height, aside: true })));

// ---- A window much higher than wide, such as a screen that was turned, has its room above and below. ----

/** Less wide than this many times its height, stages stand under each other. */
const UPRIGHT = 0.8;
export const isUpright = ({ width, height }: { width: number; height: number }): boolean => width < UPRIGHT * height;

/**
 * Whether every banner of a stage has a line of its own there. Paintings are wider than high, so even two of them are seen
 * whole that way. Figures and weapons stand beside each other until there are too many for one line.
 */
export const inLines = (cast: Cast): boolean => cast.banners.length > 1 && (facesOf(cast) > 2 || cast.kind === 'character');

/** The most height that any face gets, as a share of the width of the stage. */
const TALL_MOST = 1.25;
/** In rem: the most a thing takes, whose picture is smaller than a figure's; the names under a line of art; the dial with its words. */
const THING_MOST = 34, NAMES = 6, DIAL_UNDER = 28;
/** The height of a stage that lies under the chosen one, with its dial beside its art: a share of its width, and the least in rem. */
const UNDER = 0.45, UNDER_LEAST = 30;

/** The height a stage takes to look right in an upright window, both in `rem`; also its share of that window. */
export function heightOf(cast: Cast, { width, aside = false }: { width: number; aside?: boolean }): number {
  if (aside) return Math.max(UNDER_LEAST, UNDER * width);
  const lines = inLines(cast) ? cast.banners : [facesOf(cast)];
  const art = Math.min((KINDS[cast.kind].tall * width) / Math.max(...lines), TALL_MOST * width, isThing(cast) ? THING_MOST : Infinity);
  return lines.length * (art + NAMES) + DIAL_UNDER;
}

/** Which stages stand under each other in an upright window: more than one only where the chosen one would not fill it. */
export const below = (stages: readonly Cast[], chosen: number, { width, height }: { width: number; height: number }): number[] =>
  (isUpright({ width, height }) ? andNext(stages, chosen, height - heightOf(stages[chosen], { width }), (stage) => heightOf(stage, { width, aside: true })) : [chosen]);
