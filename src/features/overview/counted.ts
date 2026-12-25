import type { PoolPity } from '../../lib/backend/types.gen';

/**
 * What can be said of the counter of a pool: its numbers, that they are on their way, or nothing. Nothing is for somebody without a
 * saved pull, and for numbers that cannot be had: then the shell says why, and who is on has the stage alone.
 */
export type Counted = { kind: 'known'; pity: PoolPity } | { kind: 'coming' } | { kind: 'none' };
