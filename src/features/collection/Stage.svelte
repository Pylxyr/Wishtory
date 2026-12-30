<script lang="ts">
  // Whoever is chosen, unboxed and as large as there is room, and what it cost: every time it came, and all of them together. Where the
  // stage is wide for its height the words stand beside the figure, and otherwise under it, in two columns where there is room for them:
  // then nearly the whole stage is the figure's. They have one height for everybody, so that the floor stays where it is while somebody
  // walks along the wall.
  import type { OwnedItem } from '../../lib/backend/types.gen';
  import { costOf, itemKey, type Arrival } from '../../lib/domain/collection';
  import { copyLabel } from '../../lib/domain/games';
  import { pullsTaken } from '../../lib/domain/pity';
  import { dateLabel } from '../../lib/domain/time';
  import { leans } from '../../lib/motion';
  import { library, rem, session } from '../../lib/state';
  import { Art, Outcome, Skeleton, VirtualList } from '../../lib/ui';
  import Ledge from './Ledge.svelte';
  import Marks from './Marks.svelte';
  import { isLow } from './room';
  import { costWords, levelWords } from './words';

  interface Props {
    /** null as long as nobody is known: then there is the floor alone. */
    item: OwnedItem | null;
    /** Every time it came, or null as long as that is not known. */
    came: Arrival[] | null;
    /** A key is held down, and nobody stays on the stage. */
    passing: boolean;
  }
  let { item, came, passing }: Props = $props();

  const lean = leans(6);
  let rect = $state.raw<DOMRectReadOnly>();
  const low = $derived(!!rect && isLow(rect.width / rem.px, rect.height / rem.px));
  const label = $derived(item && copyLabel(session.game, item.kind, item.count));
  const cost = $derived(came && costWords(costOf(came), came));
  /** With one copy the sum says it already. */
  const single = $derived(came?.length === 1);
  const oddsOf = (arrival: Arrival) => library.pity?.find(({ pool }) => pool === arrival.pool)?.featured_odds ?? null;

  let list = $state<VirtualList>(), top = $state(0);
  $effect(() => { if (item && itemKey(item) && top) list?.scrollToRow(0); });
</script>

<div class={['stage', { low }]} bind:contentRect={rect}>
  <div class="shape">
    <div class="figure" {@attach lean}>{#if item}<Art id={item.item_id} name={item.name} kind={item.kind} whole walk={passing ? 'passes' : 'stands'} />{/if}</div>
    <div class="floor"><Ledge rank={item?.rank ?? 5} {label} /></div>
    <div class="words">
      {#if item}
        <h2>{item.name}</h2>
        <p class="level"><span>{levelWords(session.game, item.kind, item.count)}</span>{#if label}<Marks kind={item.kind} {label} />{/if}</p>
        {#if !item.item_id}<p class="muted small">Not in the catalog yet</p>{/if}
        <p class="cost">{#if cost?.sum}<b>{cost.sum}</b>{/if} <span class="muted">{cost?.rest}</span></p>
        <div class={['dates', { single }]}>
          {#if came}
            <VirtualList label="When you pulled {item.name}" count={came.length} height={low ? 1.5 : 2} spare={2} bind:top bind:this={list}>
              {#snippet row(i)}
                {const arrival = $derived(came[Math.min(i, came.length - 1)])}
                <div class="arrival">
                  <time datetime={arrival.time}>{dateLabel(arrival.time)}</time>
                  {#if !single}
                    <span class="took">
                      {#if arrival.pity === null}Not known{:else if arrival.atLeast}<span class="visually-hidden">{pullsTaken(arrival.pity, true)}</span><span aria-hidden="true">{arrival.pity}+ pulls</span>{:else}{pullsTaken(arrival.pity)}{/if}
                    </span>
                  {/if}
                  {#if arrival.outcome}<Outcome outcome={arrival.outcome} odds={oddsOf(arrival)} />{:else}<span class="muted">{arrival.poolLabel}</span>{/if}
                </div>
              {/snippet}
            </VirtualList>
          {:else if library.error}<p class="muted small">The dates could not be loaded.</p>
          {:else}{#each { length: Math.min(3, item.count) }, i (i)}<div class="arrival"><Skeleton height={1} /></div>{/each}{/if}
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .stage { container: stage / size; height: 100%; min-width: 0; }
  .shape { --reach: min(var(--space-5), var(--gutter) - 6px); display: grid; grid-template: minmax(0, 1fr) auto clamp(14.5rem, 34cqh, 16.5rem) / minmax(0, 1fr); height: 100%; }
  .figure { min-width: 0; min-height: 0; }
  .floor { --ledge: 0.375rem; }
  .words { container: words / inline-size; display: flex; flex-direction: column; min-width: 0; min-height: 0; max-width: 32rem; padding-top: var(--space-4); }
  h2 { font-size: var(--size-h1); line-height: 1.1; overflow-wrap: anywhere; }
  .level { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-1) var(--space-3); margin-top: var(--space-2); max-width: none; }
  .cost { min-height: 1.875rem; margin-top: var(--space-2); max-width: none; line-height: 1.875rem; }
  .cost b { margin-right: var(--space-1); font: var(--display-weight) var(--size-h2) / 1 var(--font-display); }
  .dates { flex: 1; min-height: 2rem; margin-top: var(--space-2); border-top: 1px solid var(--line); }
  .arrival { display: grid; grid-template-columns: 5.875rem minmax(0, 1fr) minmax(6rem, max-content); align-items: center; gap: var(--space-2); height: 2rem; font-size: var(--size-small); white-space: nowrap; }
  .single .arrival { grid-template-columns: 6.25rem minmax(0, 1fr); }
  .took { font-variant-numeric: tabular-nums; }

  /* See `isLow`. */
  .low .shape { grid-template-rows: minmax(0, 1fr) auto 11.5rem; }
  .low h2 { font-size: var(--size-h2); }
  .low .words { padding-top: var(--space-2); }
  .low .level { margin-top: var(--space-1); font-size: var(--size-small); }
  .low .cost { min-height: 1.625rem; margin-top: 0; line-height: 1.625rem; }
  .low .cost b { font-size: var(--size-h3); }
  .low .dates { margin-top: var(--space-1); }
  .low .arrival { height: 1.5rem; }

  @container stage (width >= 40rem) {
    .shape { grid-template-rows: minmax(0, 1fr) auto 11rem; }
    .words { display: grid; grid-template: repeat(4, auto) minmax(0, 1fr) / repeat(2, minmax(0, 1fr)); column-gap: var(--space-6); max-width: 66rem; }
    .words > * { grid-column: 1; }
    .dates { grid-area: 1 / 2 / -1; margin-top: 0; border-top: 0; }
  }
  @container stage (aspect-ratio > 1.3) {
    .shape { grid-template: minmax(0, 1fr) auto / minmax(0, 1fr) clamp(19rem, 42cqw, 24rem); column-gap: var(--space-6); }
    .words { display: flex; grid-area: 1 / 2 / -1 / -1; align-self: center; height: min(100%, 24rem); padding-top: 0; }
    .dates { margin-top: var(--space-2); border-top: 1px solid var(--line); }
  }
  @container stage (aspect-ratio > 1.3) and (width < 44rem) { .shape { column-gap: var(--space-4); } }
  /* In a small window the stage lies over the wall, and the cross back to it stands beside the name. */
  @container stage (aspect-ratio > 1.3) {
    :global(.over) h2 { padding-right: calc(var(--control-height) + var(--space-1)); }
    :global([data-game='zenless'] .over) h2 { font-size: var(--size-h2); }
  }
  /* Zenless's letters are wide: "Metanukimorphosis" would be broken in two. */
  @container words (width < 22rem) { :global([data-game='zenless']) h2 { font-size: var(--size-h2); } }
</style>
