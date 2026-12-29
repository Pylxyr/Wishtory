// A believable pull history: every pool is played by its real rates against the banners that were open at the time.
import { toMoment, toServerTime } from '../../domain/time';
import type { BannerEntry, CatalogItem, GameId, PoolKey } from '../types.gen';
import { fourStars, givesCharacters, itemsWhere, lossItems, openAt, pools, type PoolRules } from './game-data';
import { Random } from './random';

export interface MockPull {
  id: string; time: string; pool: PoolKey; item: CatalogItem;
  /** Name of the banner it was made on, when one is known. */
  banner: string | null;
  /** Whether a 5★ was not the featured one; null for the rest and where nothing is featured. */
  lost: boolean | null;
  /** Pulls between this one and the one before it in its pool were never saved. */
  afterGap?: boolean;
}

/** How one pool of an account looks: its share of the pulls, and the state its counter is left in. */
export interface PoolPlan {
  pool: PoolKey; share: number; open: number; guaranteed?: boolean;
  /** Pulls were made that nobody saved: `settled` long ago, with a 5★ since; `open` since the last saved 5★. */
  gap?: 'settled' | 'open';
}

const DAY = 86_400_000;
const FOUR_STAR_RATE = 0.051;

/** The rank of every pull of a pool, oldest first, ending in exactly `open` pulls without a 5★. After `gap` pulls some are missing. */
function ranks(rules: PoolRules, count: number, open: number, gap: number, random: Random): number[] {
  const closed = Math.max(0, count - open);
  let five = 0, four = 0;
  return Array.from({ length: count }, (_, i) => {
    if (i === gap) { five = 0; four = 0; }
    five++; four++;
    const hit = i === closed - 1 || (i < closed && random.chance(rules.rates[Math.min(five, rules.hard) - 1]));
    if (hit) { five = 0; return 5; }
    if (four >= 10 || random.chance(FOUR_STAR_RATE)) { four = 0; return 4; }
    return 3;
  });
}

/** How long nobody saved anything in an account with a `silence`. */
const SILENCE = 150 * DAY;

/** When a pool's pulls were made: in tens and in singles, some weeks busy and some empty. */
function moments(count: number, from: number, to: number, random: Random): number[] {
  const batches: number[] = [];
  for (let left = count; left > 0; left -= batches.at(-1)!) batches.push(left >= 10 && random.chance(0.7) ? 10 : 1);
  const gaps = batches.map(() => -Math.log(1 - random.next()));
  const scale = (to - from) / (gaps.reduce((a, b) => a + b, 0) || 1);
  let t = from;
  return batches.flatMap((size, i) => {
    t += gaps[i] * scale;
    return Array<number>(size).fill(Math.floor(t / 1000) * 1000); // a ten-pull lands in a single second
  });
}

/** Deals the items of one pool, keeping track of who is owed the featured one. */
export class Dealer {
  #owed = false;
  constructor(private game: GameId, private rules: PoolRules, private banners: readonly BannerEntry[], private random: Random) {}

  /** `outcome` forces how a 5★ falls; without it the odds decide. */
  deal(time: string, rank: number, outcome?: 'featured' | 'lost'): Omit<MockPull, 'id'> {
    const { game, rules, random } = this;
    const open = openAt(this.banners, game, rules.key, time);
    const banner = open.length ? random.pick(open) : null;
    const base = { time, pool: rules.key, banner: banner?.name ?? null, lost: null };
    if (rank === 3) return { ...base, item: random.pick(itemsWhere(game, 3)) };
    if (rank === 4) {
      const raised = itemsWhere(game, 4).filter((i) => banner?.featured_4.includes(i.id));
      return { ...base, item: raised.length && random.chance(0.5) ? random.pick(raised) : random.pick(fourStars(game, rules.key, random.chance(0.5))) };
    }
    const lost = lossItems(game, rules.key);
    if (rules.odds == null) return { ...base, item: random.pick(lost) };
    // Without a published banner, whatever a lost one never gives was the featured one.
    const featured = itemsWhere(game, 5, givesCharacters(rules.key)).filter((i) => (banner ? banner.featured_5.includes(i.id) : !lost.includes(i)));
    const won = outcome ? outcome === 'featured' : this.#owed || random.chance(rules.odds / 100);
    this.#owed = !won;
    return { ...base, item: random.pick(won ? featured : lost), lost: !won };
  }
}

/** The whole history of an account, oldest first. With a `silence` it has a long time without a pull, in the open run of the first pool. */
export function playHistory(
  game: GameId, timezone: number, count: number, plans: readonly PoolPlan[], banners: readonly BannerEntry[], now: number, seed: number, silence = false
): MockPull[] {
  const opened = Math.min(...banners.filter((b) => b.game === game).map((b) => toMoment(b.start, timezone)));
  const to = now - 2 * DAY;
  const from = Math.max(opened, to - (30 + count / 2) * DAY);
  let left = count, cut = -Infinity;
  const pulls = plans.flatMap((plan, i) => {
    const random = new Random(seed * 1000 + i);
    const rules = pools[game].find((r) => r.key === plan.pool)!;
    const size = i === plans.length - 1 ? left : Math.min(left, Math.round(count * plan.share));
    left -= size;
    const gap = plan.gap === 'open' ? size - plan.open : plan.gap ? Math.floor((size - plan.open) / 2) : 0;
    const list = ranks(rules, size, plan.open, gap, random);
    const last = list.lastIndexOf(5);
    const dealer = new Dealer(game, rules, banners, random);
    const made = moments(size, from, to, random), torn = made[gap];
    // No pull can be missing inside a ten-pull that has all ten, so where the gap falls into one, its pulls were made one by one.
    if (gap > 0 && made[gap - 1] === torn) made.forEach((t, k) => { if (t === torn) made[k] += (k - gap) * 60_000; });
    if (silence && i === 0 && size > plan.open) cut = made[size - (plan.open >> 1)];
    return made.map((t, k) => ({
      ...dealer.deal(toServerTime(t < cut ? t - SILENCE : t, timezone), list[k], k !== last || rules.odds == null ? undefined : plan.guaranteed ? 'lost' : 'featured'),
      ...(gap > 0 && k === gap && { afterGap: true })
    }));
  });
  // A stable sort: pulls of one ten-pull keep the order they were made in.
  return pulls.sort((a, b) => (a.time < b.time ? -1 : a.time > b.time ? 1 : 0)).map((p, i) => ({ id: String(1_600_000_000_000_000 + i), ...p }));
}
