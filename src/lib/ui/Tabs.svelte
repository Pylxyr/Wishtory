<script lang="ts" generics="Id extends string, Tab extends { id: Id; label: string; note?: string | null }">
  import type { Snippet } from 'svelte';
  import { tip } from './tip.svelte';

  interface Props {
    /** What the tabs switch between, for a screen reader: "Pages of Genshin Impact". */
    label: string;
    /** `note` marks a tab with a dot and says why: "An update is waiting". */
    tabs: readonly Tab[];
    selected: Id;
    onselect: (id: Id) => void;
    /** Id of the element the tabs change. Give it `role="tabpanel"` and `aria-labelledby="{id}-tab-{selected}"`. */
    controls: string;
    /** Draws a tab that is more than a word: `{#snippet tab(pool, selected)}…{/snippet}`. What it says is the tab's name. */
    tab?: Snippet<[tab: Tab, selected: boolean]>;
  }
  let { label, tabs, selected, onselect, controls, tab: content }: Props = $props();
  const idOf = (tab: { id: Id }) => `${controls}-tab-${tab.id}`;

  // Arrow keys move and select at once, as in every tab strip whose panels are there immediately.
  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    // Counted from the tab that has focus: `selected` may only follow after a view transition has begun.
    const at = tabs.findIndex((t) => idOf(t) === (e.target as HTMLElement).id);
    const next = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: tabs.length - 1 }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    const tab = tabs[(next + tabs.length) % tabs.length];
    onselect(tab.id);
    document.getElementById(idOf(tab))?.focus();
  }
</script>

<div class={['tabs', { rich: content }]} role="tablist" tabindex="-1" aria-label={label} {onkeydown}>
  {#each tabs as tab (tab.id)}
    <button type="button" role="tab" id={idOf(tab)} aria-controls={controls} aria-selected={tab.id === selected} tabindex={tab.id === selected ? 0 : -1}
      {@attach tip(tab.note)} onclick={() => onselect(tab.id)}>
      {#if content}{@render content(tab, tab.id === selected)}{:else}<span class="label" data-label={tab.label}>{tab.label}</span>{/if}
      {#if tab.note}<span class="dot"></span><span class="visually-hidden">({tab.note})</span>{/if}
    </button>
  {/each}
</div>

<style>
  .tabs { display: flex; flex-wrap: wrap; column-gap: var(--tab-gap, var(--space-5)); }
  button { position: relative; min-height: var(--control-height); color: var(--muted); font-weight: 500; white-space: nowrap; }
  @media (hover: hover) and (pointer: fine) { button:hover { color: var(--text); } }
  button[aria-selected='true'] { color: var(--text); font-weight: 600; }
  /* The bold label keeps its room while it is not selected, so choosing a tab never moves the others. */
  .label { display: inline-grid; }
  .label::after { content: attr(data-label); height: 0; overflow: hidden; visibility: hidden; font-weight: 600; }
  /* The mark of the chosen tab is the game's own: a slab in Zenless, a thin line that ends in a tick in Star Rail, a small star
     in Genshin. */
  button::after {
    content: ''; position: absolute; inset: auto 0 0.125rem; height: 0.25rem; background: var(--accent); transform: scaleX(0); transform-origin: left;
    transition: transform var(--calm) var(--ease-out);
  }
  :global([data-game='star_rail']) button::after {
    height: 0.4375rem;
    background: linear-gradient(var(--accent), var(--accent)) bottom / 100% 1px no-repeat, linear-gradient(var(--accent), var(--accent)) bottom right / 2px 100% no-repeat;
  }
  :global([data-game='genshin']) button::after {
    inset: auto auto 0 calc(50% - 0.375rem); width: 0.75rem; height: 0.75rem; transform: scale(0); transform-origin: center;
    clip-path: polygon(50% 0, 60% 40%, 100% 50%, 60% 60%, 50% 100%, 40% 60%, 0 50%, 40% 40%);
  }
  button[aria-selected='true']:nth-child(n)::after { transform: none; }
  :global(:root.by-key) button::after { transition: none; } /* what a key does is simply done */
  /* Tabs that hold more stand on one line, which the mark of the chosen one covers. */
  .rich { gap: var(--space-2) var(--space-1); border-bottom: 1px solid var(--line); }
  .rich button { display: flex; align-items: center; gap: var(--tab-inner, var(--space-3)); padding: var(--tab-padding, var(--space-2) var(--space-4) var(--space-2) var(--space-3)); border-radius: var(--radius-control) var(--radius-control) 0 0; text-align: left; white-space: normal; font-weight: 400; }
  /* They have a surface of their own: small text on `--hover` is too faint where the backdrop is at its brightest. */
  .rich button { --surface: color-mix(in srgb, var(--panel-2) 70%, transparent); }
  .rich button[aria-selected='true'] { background: var(--surface); }
  @media (hover: hover) and (pointer: fine) { .rich button:hover { background: var(--surface); } }
  .rich button:nth-child(n)::after { bottom: -1px; }
  :global([data-game='genshin']) .rich button::after { bottom: -0.375rem; }
  .dot { position: absolute; top: 0.5rem; right: -0.5rem; width: 0.375rem; height: 0.375rem; border-radius: 50%; background: var(--accent); }
  /* Contrast themes take surfaces and gradients away, and the marks and the dots are made of them. */
  @media (forced-colors: active) { button::after, .dot { forced-color-adjust: none; --accent: Highlight; } }
</style>
