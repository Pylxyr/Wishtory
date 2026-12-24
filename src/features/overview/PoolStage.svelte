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

<div class={['stage', { aside }]}>
  <div class="inside">
    {#if aside}<h2><button type="button" onclick={aside.choose}>{aside.title}</button></h2>{/if}
    <Figures {stage} last={pity?.recent_fives[0] ?? null} />
    {#if instead}{@render instead()}
    {:else if pity}<Numbers pool={pity} fours={stage.fours} aside={!!aside} nameOf={(id) => catalog.itemById(id)?.name} />{/if}
  </div>
</div>

<style>
  .stage { container: stage / size; flex: var(--room) 1 0; min-width: 0; height: 100%; }
  .inside {
    --dial: clamp(9rem, min(54cqh, 28cqw), 36rem);
    display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr) max(var(--dial), 15rem); column-gap: var(--space-5); height: 100%;
  }
  @container stage (aspect-ratio < 1.2) {
    .inside { grid-template: minmax(0, 1fr) auto / minmax(0, 1fr); row-gap: var(--space-4); --dial: clamp(9rem, min(34cqh, 42cqw), 30rem); }
  }
</style>
