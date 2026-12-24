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
{:else if isGamePage(page)}
  <div class="outline">
    <div class="tools"><Skeleton height={2.75} width={12} /><Skeleton height={2.75} width={16} /></div>
    {#if page === 'collection'}<div class="wall">{#each { length: 80 }, i (i)}<Skeleton height={6} />{/each}</div>
    {:else}<Skeleton height="100%" />{/if}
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
  .wall { display: grid; grid-template-columns: repeat(auto-fill, minmax(6rem, 1fr)); grid-auto-rows: 6rem; gap: var(--space-3); max-height: round(down, 100% + var(--space-3), 6rem + var(--space-3)); overflow: hidden; }
</style>
