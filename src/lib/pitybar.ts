/** What a History row needs to draw how far into its pity count a pull was. */
export interface PityPool { banner: string; hard_pity: number; soft_pity: number | null }
export interface BarPull { pity: number | null; rank: number; banner_key: string }

/** The guaranteed 4★ comes by the tenth pull in every pool of every game. */
const FOUR_STAR_PITY = 10;
/** Used only for a pull whose pool is not known, so the bar still shows something sensible. */
const DEFAULT_HARD = 90;
const DEFAULT_SOFT = 74;

/**
 * The pity bar of a History row: how far along the pool's own pity the pull was (a weapon or Light Cone pool
 * guarantees its top rank at 80, the Star Rail Departure Warp at 50, the rest at 90), and whether the pull was
 * made inside that pool's soft pity. `null` for a pull with no pity figure or below 4★.
 */
export function pityBar(p: BarPull, pools: readonly PityPool[]): { pct: number; soft: boolean } | null {
  if (p.pity == null || p.rank < 4) return null;
  const pool = pools.find((b) => b.banner === p.banner_key);
  const of = p.rank === 5 ? (pool?.hard_pity ?? DEFAULT_HARD) : FOUR_STAR_PITY;
  const soft = p.rank === 5 && (pool ? pool.soft_pity != null && p.pity >= pool.soft_pity : p.pity >= DEFAULT_SOFT);
  return { pct: Math.min(100, (p.pity / of) * 100), soft };
}
