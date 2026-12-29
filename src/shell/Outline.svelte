<script lang="ts">
  // What stands in the place of a page until the first answers are there: its main parts, where they will be.
  import { isGamePage, type PageId } from '../lib/domain/pages';
  import { Skeleton } from '../lib/ui';

  let { page }: { page: PageId } = $props();
</script>

{#if page === 'overview'}
  <div class="outline">
    <div class="tools pools">{#each { length: 5 }, i (i)}<Skeleton height={4} />{/each}</div>
    <div class="stage"><div class="dial"><Skeleton height="100%" /></div></div>
  </div>
{:else if page === 'insights'}
  <div class="outline halves">{#each { length: 4 }, i (i)}<Skeleton height="100%" />{/each}</div>
{:else if page === 'collection'}
  <div class="collection">
    <div class="outline">
      <div class="tools"><Skeleton height={2.75} width={16} /><Skeleton height={2.75} width={14} /></div>
      <div class="wall">{#each { length: 60 }, i (i)}<Skeleton height={6.5} />{/each}</div>
    </div>
    <div class="floor"><Skeleton height={0.375} /></div>
  </div>
{:else if isGamePage(page)}
  <div class="outline">
    <div class="tools"><Skeleton height={2.75} width={12} /><Skeleton height={2.75} width={16} /></div>
    <Skeleton height="100%" />
  </div>
{:else}
  <div class="outline column"><Skeleton height={9} /><Skeleton height={14} /><Skeleton height="100%" /></div>
{/if}

<style>
  .outline { display: grid; grid-template: auto minmax(0, 1fr) / minmax(0, 1fr); gap: var(--space-4); height: 100%; overflow: hidden; }
  .column { grid-template-rows: auto auto minmax(0, 1fr); }
  .halves { grid-template: repeat(2, minmax(0, 1fr)) / repeat(2, minmax(0, 1fr)); }
  .tools { display: flex; gap: var(--space-3); }
  .stage { display: grid; place-items: center; }
  .dial { width: min(20rem, 60cqh); aspect-ratio: 1; mask: radial-gradient(closest-side, transparent 78%, #000 79% 99%, transparent); }
  /* As many whole rows as there is room for. */
  .wall { display: grid; grid-template-columns: repeat(auto-fill, minmax(6.5rem, 1fr)); grid-auto-rows: 6.5rem; gap: var(--space-7) var(--space-4); max-height: round(down, 100% + var(--space-7), 6.5rem + var(--space-7)); overflow: hidden; }
  .collection { display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr) clamp(18.5rem, 35cqw, 40rem); gap: var(--space-6); height: 100%; }
  .floor { margin-top: calc(66cqh - 0.375rem); }
  /* Upright, the stage and its floor are above the wall; in a small window there is the wall alone. */
  @container page (width < 44rem) { .collection { grid-template-columns: minmax(0, 1fr); } .floor { display: none; } }
  @container page (width >= 44rem) and (aspect-ratio < 10 / 13) { .collection { grid-template: 43cqh minmax(0, 1fr) / minmax(0, 1fr); } .floor { grid-row: 1; margin-top: calc(43cqh - 0.375rem); } }
</style>
