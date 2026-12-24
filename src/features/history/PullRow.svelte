<script lang="ts">
  // One pull. A 5★ is a landmark: taller, in the game's own letters, with the place where it fell on the way to its guarantee.
  import type { PoolPity } from '../../lib/backend/types.gen';
  import { rankLabel } from '../../lib/domain/games';
  import { bannerTitle, type HistoryIndex } from '../../lib/domain/history';
  import { pityBar, pullsTaken } from '../../lib/domain/pity';
  import { session } from '../../lib/state';
  import { ItemIcon, Outcome } from '../../lib/ui';

  interface Props {
    index: HistoryIndex;
    /** The number of the pull. */
    i: number;
    pools: readonly PoolPity[];
    /** Two lines in place of columns, for little room. */
    tight: boolean;
  }
  let { index, i, pools, tight }: Props = $props();

  const table = $derived(index.table);
  const item = $derived(table.items[table.item[i]]), banner = $derived(table.banners[table.banner[i]]);
  const pity = $derived(table.pity[i]), atLeast = $derived(index.minimum.has(i));
  const pool = $derived(pools.find((p) => p.pool === banner.pool));
  /** "took at least 14 pulls", with the number by itself so that it can be set larger. Not without "took": the day beside it counts its pulls too. */
  const taken = $derived(pity === null ? null : `took ${pullsTaken(pity, atLeast)}`.split(/(\d+)/));
  // Where a run began is not known when its number is a minimum, so there is no place to draw either.
  const run = $derived(item.rank === 5 && !atLeast ? pityBar({ pity, rank: 5, pool: banner.pool }, pools) : null);
</script>

{#snippet pulls()}{#if taken}<span class="taken">{taken[0]}<b>{taken[1]}</b>{taken[2]}</span>{/if}{/snippet}
{#snippet result()}{#if item.rank === 5}<Outcome outcome={table.outcome[i]} odds={pool?.featured_odds ?? null} />{/if}{/snippet}

<div class={['pull', { five: item.rank === 5, four: item.rank === 4, tight }]}>
  <span class="face">{#if item.rank > 3}<ItemIcon id={item.item_id} name={item.name} rank={item.rank} size={item.rank === 5 ? (tight ? 2.75 : 3.25) : 1.875} />{/if}</span>
  <span class="who">
    <span class="visually-hidden">{rankLabel(session.game, item.rank)}</span><b class="name">{item.name}</b>
    {#if tight}
      {#if item.rank > 3}<span class="more small">{@render pulls()}{@render result()}<span class="muted">{banner.pool_label}</span></span>{/if}
    {:else if item.rank === 5 && banner.name}<span class="muted small">{bannerTitle(banner.name)}</span>{/if}
  </span>
  {#if !tight}
    <span>
      {@render pulls()}
      {#if run}<span class="run" aria-hidden="true" style:--at="{run.percent}%" style:--soft="{pool?.soft_pity ? ((pool.soft_pity - 1) / pool.hard_pity) * 100 : 100}%"></span>{/if}
    </span>
    <span class="what small">{@render result()}<span class="muted">{banner.pool_label}</span></span>
    <time class="muted small" datetime={table.time[i]}>{table.time[i].slice(11, 16)}</time>
  {/if}
</div>

<style>
  .pull { display: grid; grid-template-columns: 3.25rem minmax(0, 1.25fr) minmax(9rem, 1fr) 7rem 3rem; align-items: center; gap: 0 var(--space-4); height: 100%; padding: 0 var(--space-5) 0 var(--space-3); }
  .tight { grid-template-columns: 2.75rem minmax(0, 1fr); gap: 0 var(--space-3); padding: 0 var(--space-3); }
  .face { display: grid; justify-items: center; }
  .who, .what { display: grid; line-height: 1.3; }
  .more { display: flex; flex-wrap: wrap; gap: 0 var(--space-3); height: 1.3em; overflow: hidden; } /* what does not fit on the line is left out whole */
  time { text-align: right; }

  .name { font-weight: 400; color: var(--muted); }
  .four .name { font-weight: 500; color: var(--text); }
  .taken { color: var(--muted); font-size: var(--size-small); white-space: nowrap; }
  .taken b { font-weight: 500; color: var(--text); }

  .five { background: color-mix(in srgb, var(--gold-wash) 45%, transparent); }
  .five .name { color: var(--text); font: var(--display-weight) var(--size-h3) / 1.2 var(--font-display); }
  .five:not(.tight) .taken b { font: var(--display-weight) var(--size-h2) / 1.2 var(--font-display); }

  /* The way to the guarantee, unrolled from the dial: how far the run went, and the stretch in which the chance rises. */
  .run { position: relative; display: block; height: 0.1875rem; margin-top: 0.125rem; background: linear-gradient(to right, var(--track) var(--soft), color-mix(in srgb, var(--gold) 55%, transparent) 0); }
  .run::after { content: ''; position: absolute; inset: 0 auto 0 0; width: var(--at); background: var(--text); }
</style>
