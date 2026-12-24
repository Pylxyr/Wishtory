<script lang="ts">
  import { place } from './place';
  import { tips } from './tip.svelte';

  let node = $state<HTMLElement>();
  /** In the top layer, so that neither a dialog covers it nor a scrolling box cuts it off. */
  $effect(() => { node?.showPopover(); follow(); });
  /** Focus can scroll its button into view after the tooltip is there. */
  function follow() { if (node && tips.shown) place(node, tips.shown.owner, tips.shown.side); }
</script>

<svelte:window onblur={() => tips.hide()} onresize={() => tips.hide()} onwheelcapture={() => tips.hide()} onscrollcapture={follow}
  onkeydowncapture={(e) => { if (e.key === 'Escape') tips.hide(); }} />

{#key tips.shown}
  {#if tips.shown}
    {const tip = $derived(tips.shown)}
    <div class="tooltip" id="tooltip" role="tooltip" popover="manual" bind:this={node} onpointerenter={() => tips.keep()} onpointerleave={() => tips.hide()}>
      {tip.text}{#if tip.keys}<kbd>{tip.keys}</kbd>{/if}
    </div>
  {/if}
{/key}

<style>
  .tooltip {
    position: fixed; inset: auto; margin: 0; padding: var(--space-1) var(--space-2); max-width: min(17.5rem, calc(100vw - 1rem)); border: var(--stroke) solid var(--line);
    border-radius: min(var(--radius-control), 0.5rem); background: var(--panel-2); color: var(--text); font-size: var(--size-small); box-shadow: var(--float);
    animation: appear var(--instant) var(--ease-out);
  }
  @keyframes appear { from { opacity: 0; } }
  kbd { margin-left: var(--space-2); font: inherit; font-size: var(--size-note); color: var(--muted); white-space: nowrap; }
</style>
