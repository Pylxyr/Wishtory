<script lang="ts">
  import { opens, shut } from './opens';
  import { place } from './place';
  import { tips } from './tip.svelte';

  let node = $state<HTMLElement>();
  /**
   * In the top layer, so that neither a dialog covers it nor a scrolling box cuts it off. From one control to the next it is the
   * same one, which is there at once.
   */
  $effect(() => {
    if (!node) return;
    if (!tips.shown) return shut(node);
    follow();
    if (!node.matches(':popover-open')) node.showPopover();
  });
  /** Focus can scroll its button into view after the tooltip is there. */
  function follow() { if (node && tips.shown) place(node, tips.shown.owner, tips.shown.side); }
</script>

<svelte:window onblur={() => tips.hide()} onresize={() => tips.hide()} onwheelcapture={() => tips.hide()} onscrollcapture={follow}
  onkeydowncapture={(e) => { if (e.key === 'Escape') tips.hide(); }} />

{#if tips.shown}
  {const tip = $derived(tips.shown)}
  <div class="tooltip opens hint" id="tooltip" role="tooltip" popover="manual" bind:this={node} onpointerenter={() => tips.keep()} onpointerleave={() => tips.hide()} transition:opens>
    {tip.text}{#if tip.keys}<kbd>{tip.keys}</kbd>{/if}
  </div>
{/if}

<style>
  .tooltip {
    position: fixed; inset: auto; margin: 0; padding: var(--space-1) var(--space-2); max-width: min(17.5rem, calc(100vw - 1rem)); border: var(--stroke) solid var(--line);
    border-radius: min(var(--radius-control), 0.5rem); background: var(--panel-2); color: var(--text); font-size: var(--size-small); box-shadow: var(--float);
  }
  kbd { margin-left: var(--space-2); font: inherit; font-size: var(--size-note); color: var(--muted); white-space: nowrap; }
</style>
