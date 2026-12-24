<script lang="ts">
  // The stage of one pool: who is on, and beside them the dial. In an upright place the dial stands under them. Its sizes come
  // from its own room, so the same stage fills a whole window or stands small next to another one.
  import type { Snippet } from 'svelte';
  import type { PoolPity } from '../../lib/backend/types.gen';
  import type { Stage } from '../../lib/domain/stage';
  import { catalog } from '../../lib/state';
  import Figures from './Figures.svelte';
  import Numbers from './Numbers.svelte';

  interface Props {
    stage: Stage; pity: PoolPity | null;
    /** Set for a stage next to the chosen one: its pool's name, and what choosing it does. */
    aside?: { title: string; choose: () => void };
    /** Stands in the place of the dial. */
    instead?: Snippet;
  }
  let { stage, pity, aside, instead }: Props = $props();
</script>

<div class={['stage', { aside, instead }]}>
  <div class="inside">
    {#if aside}<h2><button type="button" onclick={aside.choose}>{aside.title}</button></h2>{/if}
    <Figures {stage} last={pity?.recent_fives[0] ?? null} level={aside ? 3 : 2} />
    {#if instead}{@render instead()}
    {:else if pity}<Numbers pool={pity} fours={stage.fours} lastShown={!stage.featured.length} aside={!!aside} nameOf={(id) => catalog.itemById(id)?.name} />{/if}
  </div>
</div>

<style>
  .stage { container: stage / size; height: 100%; }
  .inside {
    --dial: min(56cqh, 28cqw, 36rem); --least: 16.5rem;
    display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr) max(var(--dial), var(--least)); column-gap: var(--space-5); height: 100%;
  }
  .instead .inside { --least: min(40cqw, 22rem); }
  @container stage (aspect-ratio < 1.2) {
    .inside { grid-template: minmax(0, 1fr) auto / minmax(0, 1fr); row-gap: var(--space-4); --dial: min(36cqh, 42cqw, 28rem); }
    .aside .inside { grid-template-rows: auto minmax(0, 1fr) auto; }
  }
  /* Where the page scrolls, how to begin comes before who is on. */
  @container page (width < 46rem) { .instead .inside { grid-template-rows: auto minmax(0, 1fr); } }
  h2 { justify-self: center; }
  h2 button { min-height: var(--control-height-small); padding: 0 var(--space-3); border-radius: var(--radius-control); }
  h2 button:hover { background: var(--hover); }
</style>
