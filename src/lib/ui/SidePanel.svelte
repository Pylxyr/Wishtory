<script lang="ts">
  // Details beside what they belong to. The list stays usable while it is open; without room for both, it covers the list.
  import { tick, type Snippet } from 'svelte';
  import IconButton from './IconButton.svelte';
  import { opens } from './opens';

  interface Props {
    open: boolean;
    /** Names what is shown: "Furina". */
    title: string;
    onclose: () => void;
    /** What the details belong to; it takes the whole width while nothing is open. */
    beside: Snippet;
    /** The details. */
    children: Snippet;
  }
  let { open, title, onclose, beside, children }: Props = $props();
  const id = $props.id();

  let panel = $state<HTMLElement>();

  /** Takes focus, and hands it back to whatever opened it. */
  $effect(() => {
    if (!open || !panel) return;
    const node = panel, before = document.activeElement;
    node.focus({ preventScroll: true });
    return async () => {
      await tick(); // in little room the list is only visible again after this
      const now = document.activeElement; // still in the panel, as long as that can be seen
      if (before instanceof HTMLElement && before.isConnected && (!now || now === document.body || node.contains(now))) before.focus();
    };
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -- Escape closes it, also from the list beside it -->
<div class={['split', { open }]} onkeydown={(e) => { if (open && e.key === 'Escape') { e.stopPropagation(); onclose(); } }}>
  <div class="beside">{@render beside()}</div>
  {#if open}
    <aside class="cut opens slides" aria-labelledby={id} tabindex="-1" bind:this={panel} transition:opens>
      <header><h2 {id}>{title}</h2><IconButton icon="close" label="Close" onclick={onclose} /></header>
      <div class="body">{@render children()}</div>
    </aside>
  {/if}
</div>

<style>
  .split { container-type: size; position: relative; height: 100%; min-height: 0; }
  .beside { height: 100%; min-width: 0; overflow: auto; }
  aside {
    position: absolute; inset: 0 0 0 auto; width: 22rem; display: flex; flex-direction: column; overflow: hidden;
    --surface: var(--panel); --edge: var(--line); --cut: var(--cut-panel); border-radius: var(--radius);
  }
  aside:focus { outline: none; }
  aside:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .open > .beside { margin-right: calc(22rem + var(--space-4)); }
  header { display: flex; align-items: start; gap: var(--space-3); padding: var(--space-5) var(--space-4) var(--space-3) var(--space-5); }
  header > :global(button) { margin-top: calc((1.2 * var(--size-h3) - var(--control-height-small)) / 2); } /* level with the first line of the title */
  h2 { flex: 1; min-width: 0; font-size: var(--size-h3); overflow-wrap: anywhere; }
  .body { flex: 1; min-height: 0; overflow: auto; padding: 0 var(--space-5) var(--space-5); }
  @container (width < 48rem) {
    aside { --surface: var(--panel-2); width: auto; left: 0; }
    .open > .beside { margin-right: 0; visibility: hidden; } /* also out of reach for the keyboard */
  }
</style>
