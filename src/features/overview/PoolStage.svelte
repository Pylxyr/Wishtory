<script lang="ts">
  // The stage of one pool: who is on, and beside them the dial. In an upright place the dial stands under them. Its sizes come
  // from its own room, so the same stage fills a whole window or stands small next to another one.
  import type { Snippet } from 'svelte';
  import type { Stage } from '../../lib/domain/stage';
  import type { Counted } from './counted';
  import Figures from './Figures.svelte';
  import Numbers from './Numbers.svelte';

  type Props = {
    stage: Stage; counted: Counted;
    /** It is known who is on. */
    told: boolean;
  } & ({
    /** Set for a stage next to the chosen one: its pool's name, and what choosing it does. */
    aside: { title: string; choose: () => void }; instead?: undefined; scrolls?: undefined;
  } | {
    /** Stands in the place of the dial. */
    instead?: Snippet; aside?: undefined;
    /** The page is higher than the window. */
    scrolls: boolean;
  });
  let { stage, counted, told, aside, instead, scrolls }: Props = $props();
  const pity = $derived(counted.kind === 'known' ? counted.pity : null);
  const crowd = $derived(stage.featured.length > 2);
  /** How far one is, or how to begin, comes before who is on. Where all of it is in sight the dial keeps the place it has in every pool. */
  const first = $derived(instead || (crowd && scrolls && counted.kind !== 'none'));
</script>

{#snippet title()}<h2><button type="button" onclick={aside?.choose}><span>{aside?.title}</span></button></h2>{/snippet}
{#snippet numbers()}
  {#if instead}{@render instead()}
  {:else if counted.kind !== 'none'}<Numbers pool={pity} fours={stage.fours} lastShown={told && !stage.featured.length} title={aside && title} />
  {:else if aside}<div class="named">{@render title()}</div>{/if}
{/snippet}

<!-- A stage that stands aside is read from its name on. -->
<div class={['stage', { aside, instead, alone: !instead && counted.kind === 'none' }]}>
  <div class={['shape', { roomy: crowd || instead, first }]}>
    <div class="inside">
      {#if aside}{@render numbers()}{/if}
      <Figures {stage} {told} last={pity?.recent_fives[0] ?? null} level={aside ? 3 : 2} />
      {#if !aside}{@render numbers()}{/if}
    </div>
  </div>
</div>

<style>
  .stage { container: stage / size; height: 100%; }
  /* Its shape is decided once, here and for an upright window in `Overview`, and everything on the stage asks for it. `--under`: the
     dial stands under the art and not beside it. `--lines`: every banner has a line of its own. */
  .shape { height: 100%; --rest: minmax(0, 1fr); } /* what the numbers leave belongs to the art */
  @container stage (aspect-ratio < 1.2) { .shape { --under: 1; } }
  @container page (width < 46rem) { .roomy { --under: 1; } }
  @container page (width < 33rem) { .shape { --under: 1; --lines: 1; } }
  .inside {
    --dial: min(56cqh, 28cqw, 36rem); --least: 16.5rem;
    display: grid; grid-template: var(--rest) / minmax(0, 1fr) max(var(--dial), var(--least)); height: 100%;
    column-gap: max(var(--space-5), var(--gutter)); /* the art comes a gutter over its place when it leans, and never under a word */
  }
  .aside .inside { --least: 17.5rem; } /* the longest name of a pool on one line, clear of art that leans */
  .aside .inside > :global(:first-child) { order: 1; }
  .instead .inside { --least: min(40cqw, 22rem); }
  .alone .inside { grid-template-columns: minmax(0, 1fr); }
  /* Where a narrow window has no height for all of this, the stage is as high as what stands on it, and at least fills the window.
     Its dial takes the height of the window that the words leave. */
  @container page (width < 46rem) and (height < 80rem) {
    .stage { container-type: inline-size; display: grid; height: auto; }
    .shape { display: grid; grid-template-columns: minmax(0, 1fr); --rest: 1fr; --art: clamp(13rem, 45cqw, 20rem); --framed-most: var(--art); /* one frame alone would be as wide as the window */ }
    .inside { height: auto; --dial: clamp(6.5rem, 100cqh - 12.5rem, 28cqw); }
  }
  @container style(--under: 1) {
    .inside { grid-template: var(--rest) auto / minmax(0, 1fr); row-gap: var(--space-4); --dial: min(max(36cqh, 8.5rem), 42cqw, 28rem); }
    .instead .inside { row-gap: var(--space-6); }
  }
  @container page (width < 46rem) {
    .first .inside { grid-template-rows: auto var(--rest); }
    .first .inside > :global(:last-child) { order: -1; }
  }
  .named { display: grid; place-content: center; }
  h2 { position: static; margin: 0 calc(-1 * var(--space-3)); } /* its words, not its room, stand in line with the others */
  h2 span { position: relative; top: var(--display-shift); }
  h2 button { min-height: var(--control-height-small); padding: 0 var(--space-3); border-radius: var(--radius-control); }
  @media (hover: hover) and (pointer: fine) { h2 button:hover { background: var(--hover); } }
  /* The name of the pool is the button, and all of its stage is where it can be clicked. Only the name gives way when it is pressed: with
     the button all that can be clicked would shrink to it, and the mouse would let go of nothing. */
  .aside { position: relative; }
  h2 button::after { content: ''; position: absolute; z-index: 1; inset: 0; }
  h2 span { display: block; transition: transform var(--quick) var(--ease-out); }
  h2 button:active span { transform: scale(0.97); }
</style>
