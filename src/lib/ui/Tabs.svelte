<script lang="ts" generics="Id extends string">
  import { tip } from './tip.svelte';

  interface Props {
    /** What the tabs switch between, for a screen reader: "Pages of Genshin Impact". */
    label: string;
    /** `note` marks a tab with a dot and says why: "An update is waiting". */
    tabs: readonly { id: Id; label: string; note?: string | null }[];
    selected: Id;
    onselect: (id: Id) => void;
    /** Id of the element the tabs change. Give that element `role="tabpanel"` and `aria-labelledby="tab-…"`. */
    controls: string;
  }
  let { label, tabs, selected, onselect, controls }: Props = $props();
  let list: HTMLElement;

  // Arrow keys move and select at once, as in every tab strip whose panels are there immediately.
  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    // Counted from the tab that has focus: `selected` may only follow after a view transition has begun.
    const at = tabs.findIndex((t) => `tab-${t.id}` === (e.target as HTMLElement).id);
    const next = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: tabs.length - 1 }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    const tab = tabs[(next + tabs.length) % tabs.length];
    onselect(tab.id);
    list.querySelector<HTMLElement>(`#tab-${tab.id}`)?.focus();
  }
</script>

<div class="tabs" role="tablist" tabindex="-1" aria-label={label} bind:this={list} {onkeydown}>
  {#each tabs as tab (tab.id)}
    <button type="button" role="tab" id="tab-{tab.id}" aria-controls={controls} aria-selected={tab.id === selected} tabindex={tab.id === selected ? 0 : -1}
      {@attach tip(tab.note)} onclick={() => onselect(tab.id)}>
      <span class="label" data-label={tab.label}>{tab.label}</span>
      {#if tab.note}<span class="dot"></span><span class="visually-hidden">({tab.note})</span>{/if}
    </button>
  {/each}
</div>

<style>
  .tabs { display: flex; flex-wrap: wrap; column-gap: var(--space-5); }
  @media (max-width: 1279.98px) { .tabs { column-gap: var(--space-4); } }
  button { position: relative; min-height: var(--control-height); color: var(--muted); font-weight: 500; white-space: nowrap; }
  button:hover { color: var(--text); }
  button[aria-selected='true'] { color: var(--text); font-weight: 600; }
  /* The bold label keeps its room while it is not selected, so choosing a tab never moves the others. */
  .label { display: inline-grid; }
  .label::after { content: attr(data-label); height: 0; overflow: hidden; visibility: hidden; font-weight: 600; }
  button::after {
    content: ''; position: absolute; inset: auto 0 4px; height: 2px; background: var(--accent); transform: scaleX(0);
    transition: transform var(--calm) var(--ease-out);
  }
  button[aria-selected='true']::after { transform: none; }
  .dot { position: absolute; top: 8px; right: -8px; width: 6px; height: 6px; border-radius: 50%; background: var(--gold); }
</style>
