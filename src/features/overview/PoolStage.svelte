<script lang="ts">
  // The stage of one pool: who is on, and beside them the dial. In an upright place the dial stands under them. Its sizes come
  // from its own room, so the same stage fills a whole window or stands small next to another one.
  import type { Snippet } from 'svelte';
  import type { PoolPity } from '../../lib/backend/types.gen';
  import type { Stage } from '../../lib/domain/stage';
  import { Skeleton } from '../../lib/ui';
  import Figures from './Figures.svelte';
  import Numbers from './Numbers.svelte';

  interface Props {
    stage: Stage; pity: PoolPity | null;
    /** It is known who is on. */
    told: boolean;
    /** Its numbers are on their way. Where they cannot be had the shell says why, and who is on has the stage alone. */
    loading: boolean;
    /** Set for a stage next to the chosen one: its pool's name, and what choosing it does. */
    aside?: { title: string; choose: () => void };
    /** Stands in the place of the dial. */
    instead?: Snippet;
  }
  let { stage, pity, told, loading, aside, instead }: Props = $props();
  const crowd = $derived(stage.featured.length > 2);
</script>

{#snippet title()}<h2><button type="button" onclick={aside?.choose}><span>{aside?.title}</span></button></h2>{/snippet}
{#snippet numbers()}
  {#if instead}{@render instead()}
  {:else if pity}<Numbers pool={pity} fours={stage.fours} lastShown={told && !stage.featured.length} title={aside && title} />
  {:else if loading}
    <div class="wait"><div class="ring"><Skeleton height="100%" /></div><Skeleton height={1.5} width={12} /><Skeleton width={8} />{@render (aside && title)?.()}</div>
  {:else if aside}<div class="named">{@render title()}</div>{/if}
{/snippet}

<!-- A stage that stands aside is read from its name on. -->
<div class={['stage', { aside, instead, alone: !instead && !pity && !loading }]}>
  <div class={['shape', { roomy: crowd || instead }]}>
    <div class="inside">
      {#if aside}{@render numbers()}{/if}
      <Figures {stage} {told} last={pity?.recent_fives[0] ?? null} level={aside ? 3 : 2} />
      {#if !aside}{@render numbers()}{/if}
    </div>
  </div>
</div>

<style>
  .stage { container: stage / size; height: 100%; }
  /* Its shape is decided here once, and everything on the stage asks for it. `--under`: the dial stands under the art and not
     beside it. `--lines`: every banner has a line of its own. */
  .shape { height: 100%; --rest: minmax(0, 1fr); } /* what the numbers leave belongs to the art */
  @container stage (aspect-ratio < 1.2) { .shape { --under: 1; } }
  @container stage (aspect-ratio < 0.8) { .shape { --lines: 1; } }
  @container page (width < 46rem) { .roomy { --under: 1; } }
  @container page (width < 33rem) { .shape { --under: 1; --lines: 1; } }
  .inside {
    --dial: min(56cqh, 28cqw, 36rem); --least: 16.5rem;
    display: grid; grid-template: var(--rest) / minmax(0, 1fr) max(var(--dial), var(--least)); column-gap: var(--space-5); height: 100%;
  }
  .aside .inside > :global(:first-child) { order: 1; }
  .instead .inside { --least: min(40cqw, 22rem); }
  .alone .inside { grid-template-columns: minmax(0, 1fr); }
  .wait { display: grid; align-content: center; justify-items: center; gap: var(--space-3); }
  .ring { width: min(var(--dial), 100%); aspect-ratio: 1; margin-bottom: var(--space-4); border-radius: 50%; overflow: hidden; mask: radial-gradient(closest-side, transparent 86%, black 86.5%); }
  /* Where a narrow window has no height for all of this, the stage is as high as what stands on it, and at least fills the window.
     Its dial takes the height of the window that the words leave. */
  @container page (width < 46rem) and (height < 80rem) {
    .stage { container-type: inline-size; display: grid; height: auto; }
    .shape { display: grid; grid-template-columns: minmax(0, 1fr); --rest: 1fr; --art: clamp(13rem, 45cqw, 20rem); }
    .inside { height: auto; --dial: clamp(6.5rem, 100cqh - 12.5rem, 28cqw); }
  }
  @container style(--under: 1) {
    .inside { grid-template: var(--rest) auto / minmax(0, 1fr); row-gap: var(--space-4); --dial: min(max(36cqh, 8.5rem), 42cqw, 28rem); }
    .instead .inside { row-gap: var(--space-6); }
  }
  /* Where the page scrolls, how to begin comes before who is on. */
  @container page (width < 46rem) { .instead .inside { grid-template-rows: auto var(--rest); } }
  .named { display: grid; place-content: center; }
  h2 { position: static; margin: 0 calc(-1 * var(--space-3)); } /* its words, not its room, stand in line with the others */
  h2 span { position: relative; top: var(--display-shift); }
  h2 button { min-height: var(--control-height-small); padding: 0 var(--space-3); border-radius: var(--radius-control); }
  @media (hover: hover) and (pointer: fine) { h2 button:hover { background: var(--hover); } }
  /* The name of the pool is the button, and all of its stage is where it can be clicked. */
  .aside { position: relative; }
  h2 button::after { content: ''; position: absolute; z-index: 1; inset: 0; }
</style>
