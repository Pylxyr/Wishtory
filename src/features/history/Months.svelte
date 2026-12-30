<script lang="ts">
  // The way through the years: every month of the list with the 5★ that came in it. Pressing one goes there.
  import { untrack } from 'svelte';
  import type { HistoryIndex, Month } from '../../lib/domain/history';
  import { groupDigits, plural } from '../../lib/domain/format';
  import { monthLabel } from '../../lib/domain/time';
  import { session } from '../../lib/state';
  import { ItemIcon, VirtualList } from '../../lib/ui';

  interface Props { index: HistoryIndex; months: readonly Month[]; /** The place among them of the month that is on screen. */ here: number; onopen: (month: Month) => void }
  let { index, months, here, onopen }: Props = $props();
  /** Faces that fit on one line; a month with more says how many in words. */
  const FIT = 4;

  // The marked month comes into view when it changes, so that the column says where in the years one is. But nothing moves
  // under the pointer or the focus.
  let nav: HTMLElement, list = $state<VirtualList>();
  const marked = $derived(months[here]?.month);
  $effect(() => {
    void marked;
    untrack(() => { if (!nav.matches(':hover') && !nav.contains(document.activeElement)) list?.revealRow(here); });
  });
</script>

<nav aria-label="Months" bind:this={nav}>
  <VirtualList label="Months" count={months.length} height={(m) => (months[m].fives.length ? 5.25 : 2.75)} spare={4} bind:this={list}>
    {#snippet row(m)}
      {const month = $derived(months[m])}
      {const { items, item } = $derived(index.table)}
      <button type="button" class={{ here: m === here }} aria-current={m === here ? 'true' : undefined} onclick={() => onopen(month)}>
        <span class="line"><b>{monthLabel(month.month)}</b><span class="muted small">{plural(month.pulls, 'pull')}</span></span>
        {#if month.fives.length}
          <span class="faces"><span class="visually-hidden">{plural(month.fives.length, session.info.r5, session.info.r5)}:</span>
            {#each month.fives.slice(0, FIT) as i (i)}<ItemIcon id={items[item[i]].item_id} name={items[item[i]].name} kind={items[item[i]].kind} rank={5} size={2} alone />{/each}
            {#if month.fives.length > FIT}<span class="muted small">and {groupDigits(month.fives.length - FIT)} more</span>{/if}
          </span>
        {/if}
      </button>
    {/snippet}
  </VirtualList>
</nav>

<style>
  nav { height: 100%; min-height: 0; }
  button { position: relative; display: grid; align-content: center; gap: var(--space-1); width: 100%; height: 100%; padding: 0 var(--space-4); border-radius: var(--radius-control); text-align: left; }
  @media (hover: hover) and (pointer: fine) { button:hover { background: var(--hover); } }
  .here { background: var(--hover); }
  @media (forced-colors: active) {
    .here::before { forced-color-adjust: none; background: Highlight; }
    .here b { text-decoration: underline; }
  }
  button:focus-visible { outline-offset: -2px; }
  .here::before { content: ''; position: absolute; inset: 25% auto 25% 0; width: 0.1875rem; background: var(--accent); }
  .line { display: flex; align-items: baseline; justify-content: space-between; gap: var(--space-3); }
  b { font-weight: 500; }
  .faces { display: flex; align-items: center; gap: var(--space-1); }
</style>
