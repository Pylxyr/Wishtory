<script lang="ts">
  // One pull. A 5★ is a landmark: taller, in the game's own letters, with the place where it fell on the way to its guarantee.
  // Everything else is quiet. What the number means stands once, at the head of the list, and in words for who hears the row.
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
    /** Two lines for little room: the number and the time stand at the right end, one over the other. */
    tight: boolean;
  }
  let { index, i, pools, tight }: Props = $props();

  const table = $derived(index.table);
  const item = $derived(table.items[table.item[i]]), banner = $derived(table.banners[table.banner[i]]);
  const doubtful = $derived(index.doubtful.has(i));
  const pity = $derived(table.pity[i]), atLeast = $derived(index.minimum.has(i));
  const pool = $derived(pools.find((p) => p.pool === banner.pool));
  const doubt = $derived(doubtful ? 'Possible repeat, not counted' : item.rank_is_known ? null : 'Rarity unknown');
  // Where a run began is not known when its number is a minimum, so there is no place to draw either. Nor is there in a pool without a counter.
  const run = $derived(pool && item.rank === 5 && !atLeast ? pityBar({ pity, rank: 5, pool: pool.pool }, pools) : null);
</script>

{#snippet taken()}
  {#if pity !== null && !doubt}
    <span class="visually-hidden">took {pullsTaken(pity, atLeast)}</span>
    <span class="taken" aria-hidden="true">{#if atLeast && !tight}<span class="small">at least</span>{' '}{/if}<b>{pity}</b>{#if atLeast && tight}+{/if}</span>
  {/if}
{/snippet}
{#snippet result()}{#if item.rank === 5 && !doubtful}<Outcome outcome={table.outcome[i]} odds={pool?.featured_odds ?? null} />{/if}{/snippet}

<div class={['pull', { five: item.rank === 5, four: item.rank === 4, plain: item.rank === 3 && !doubt, tight }]}>
  <span class="face">{#if item.rank > 3}<ItemIcon id={item.item_id} name={item.name} kind={item.kind} rank={item.rank} size={item.rank === 5 ? (tight || doubtful ? 2.75 : 3.25) : 1.875} />{/if}</span>
  <span class="who">
    {#if item.rank_is_known}<span class="visually-hidden">{rankLabel(session.game, item.rank)}</span>{/if}
    <b class="name">{item.name}</b>
    {#if !tight && item.rank === 5 && banner.name}
      <span class="muted small banner">{bannerTitle(banner.name)}</span>
    {/if}
  </span>
  {#if tight}
    {#if item.rank > 3 || doubt}
      <span class="more small">{#if doubt}<span>{doubt}</span>{/if}{@render result()}<span class="muted">{banner.pool_label}</span></span>
      <span class="pity">{@render taken()}</span>
    {/if}
  {:else}
    <span class="pity">
      {#if doubt}<span class="small doubt">{doubt}</span>{/if}{@render taken()}
      {#if run}<span class="run" aria-hidden="true" style:--at="{run.percent}%" style:--soft="{pool?.soft_pity ? ((pool.soft_pity - 1) / pool.hard_pity) * 100 : 100}%"></span>{/if}
    </span>
    <span class="what small">{@render result()}<span class="muted">{banner.pool_label}</span></span>
  {/if}
  <time class="muted small" datetime={table.time[i]}>{table.time[i].slice(11, 16)}</time>
</div>

<style>
  /* `--columns` is set by the page, for the rows and the head of the list alike. */
  .pull { display: grid; grid-template-columns: var(--columns); align-items: center; gap: 0 var(--space-4); height: 100%; padding: 0 var(--space-5) 0 var(--space-3); }
  .tight { gap: 0 var(--space-2); align-content: center; padding: 0 var(--space-3); }
  .face { display: grid; justify-items: center; }
  .who { overflow-wrap: anywhere; }
  .who, .what { display: grid; line-height: 1.3; }
  .tight .face { grid-row: 1 / 3; }
  .more { grid-column: 2; grid-row: 2; display: flex; flex-wrap: wrap; gap: 0 var(--space-2); line-height: 1.25; }
  .tight .pity { grid-column: 3; grid-row: 1; text-align: right; }
  @container page (width < 80rem) { .banner { display: none; } }
  time { text-align: right; }
  .doubt { display: block; line-height: 1.3; }
  .tight time { grid-column: 3; grid-row: 2; font-size: var(--size-note); }
  .tight.plain time { grid-row: 1; }

  .name { font-weight: 400; color: var(--muted); }
  .four .name { color: var(--text); }
  .taken { color: var(--muted); white-space: nowrap; }
  .taken b { font-weight: 400; }

  .five { background: color-mix(in srgb, var(--gold-bright) 10%, transparent); }
  .five .name { color: var(--text); font: var(--display-weight) var(--size-h3) / 1.2 var(--font-display); }
  .five .taken b { color: var(--text); font: var(--display-weight) var(--size-h2) / 1.2 var(--font-display); }
  .five.tight .taken b { font-size: var(--size-h3); }

  /* The way to the guarantee, unrolled from the dial: how far the run went, and the stretch in which the chance rises. */
  .run { position: relative; display: block; height: 0.1875rem; margin-top: 0.125rem; background: linear-gradient(to right, var(--track) var(--soft), color-mix(in srgb, var(--gold) 55%, transparent) 0); }
  .run::after { content: ''; position: absolute; inset: 0 auto 0 0; width: var(--at); background: var(--text); }
</style>
