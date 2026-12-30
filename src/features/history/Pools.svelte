<script lang="ts">
  // The pools beside the list: choosing one narrows the list down to it, and each says how far its two counters are.
  import type { PoolKey, PoolPity } from '../../lib/backend/types.gen';
  import { counterOf } from '../../lib/domain/dial';
  import { groupDigits, plural } from '../../lib/domain/format';
  import type { HistoryIndex } from '../../lib/domain/history';
  import { session } from '../../lib/state';
  import { MiniDial, Ranked } from '../../lib/ui';
  import { sinceWords } from './words';

  interface Props {
    pools: readonly PoolPity[];
    /** Those that have pulls and no counter. */
    uncounted: HistoryIndex['uncounted'];
    total: number; value: PoolKey | null;
  }
  let { pools, uncounted, total, value = $bindable() }: Props = $props();
  const { r4 } = session.info;
  const four = (p: PoolPity) => sinceWords(r4, counterOf({ pity: p.four_pity, at_least: p.four_at_least, total: p.total }), p.four_stars > 0);
  const name = $props.id();
  /** Five digits and more are written smaller: the column is as wide as the dials below it. */
  const long = (pulls: number) => pulls >= 10_000;
</script>

<fieldset>
  <legend class="visually-hidden">Pool</legend>
  <label class={{ on: value === null }}>
    <input class="visually-hidden" type="radio" {name} value={null} bind:group={value} />
    <span class={['all', { long: long(total) }]}>{groupDigits(total)}</span><span class="words"><b>All pools</b></span>
  </label>
  {#each pools as pool (pool.pool)}
    <label class={{ on: value === pool.pool }}>
      <input class="visually-hidden" type="radio" {name} value={pool.pool} bind:group={value} />
      <MiniDial {...counterOf(pool)} hard={pool.hard_pity} soft={pool.soft_pity} size={3} />
      <span class="words"><b>{pool.label}</b><span class="muted small"><Ranked text={pool.total ? four(pool) : plural(0, 'pull')} /></span></span>
    </label>
  {/each}
  {#each uncounted as pool (pool.pool)}
    <label class={{ on: value === pool.pool }}>
      <input class="visually-hidden" type="radio" {name} value={pool.pool} bind:group={value} />
      <span class={['all', { long: long(pool.total) }]}>{groupDigits(pool.total)}</span><span class="words"><b>{pool.label}</b></span>
    </label>
  {/each}
</fieldset>

<style>
  fieldset { display: grid; align-content: start; gap: var(--space-1); }
  label { position: relative; display: flex; align-items: center; gap: var(--space-3); min-height: 4rem; padding: var(--space-2) var(--space-1) var(--space-2) var(--space-3); border-radius: var(--radius-control); cursor: pointer; }
  @media (hover: hover) and (pointer: fine) { label:hover { background: var(--hover); } }
  .on { background: var(--hover); }
  @media (forced-colors: active) {
    .on::before { forced-color-adjust: none; background: Highlight; }
    .on b { text-decoration: underline; }
  }
  label:has(:focus-visible) { outline: 2px solid var(--accent); outline-offset: -2px; }
  .on::before { content: ''; position: absolute; inset: 25% auto 25% 0; width: 0.1875rem; background: var(--accent); }
  .words { display: grid; line-height: 1.35; min-width: 0; text-wrap: balance; }
  b { font-weight: 500; }
  .on b { font-weight: 600; }
  .all { width: 3rem; text-align: center; font: var(--display-weight) var(--size-body) / 1 var(--font-display); }
  .long { font-size: var(--size-note); letter-spacing: -0.03em; } /* the widest letters, Zenless's, then hold 50,000 */
</style>
