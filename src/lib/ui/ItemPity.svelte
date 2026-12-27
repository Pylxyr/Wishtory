<script lang="ts">
  // A face with the pulls it took under it, gold when the 50/50 was won. For a row of the last ones, where no name stands
  // beside them: name, pulls and result are its tooltip and what a screen reader says. "14+" is "at least 14 pulls".
  import type { PullOutcome } from '../backend/types.gen';
  import { outcomeWords } from '../domain/outcome';
  import { pullsTaken } from '../domain/pity';
  import Icon from './Icon.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import { tip } from './tip.svelte';

  interface Props {
    /** A `FiveStar`, a `FourStar` or a `Highlight`. */
    item: { item_id: string; name: string; pity: number | null; at_least: boolean; outcome?: PullOutcome | null };
    rank?: 5 | 4;
    /** `featured_odds` of its pool. */
    odds?: number | null;
    /** Of the face, in rem. */
    size?: number;
  }
  let { item, rank = 5, odds = null, size = 2.75 }: Props = $props();
  const words = $derived(outcomeWords(item.outcome ?? null, odds));
  const all = $derived([item.name, item.pity !== null && pullsTaken(item.pity, item.at_least), words?.mark === 'unknown' ? 'result not known yet' : words?.text].filter(Boolean).join(', '));
</script>

<span class="item" role="img" aria-label={all} {@attach tip(all)}>
  <ItemIcon id={item.item_id} name={item.name} {rank} {size} />
  {#if item.pity !== null}
    <span class={['pity', words?.tone]}>{#if words}<Icon name={words.mark} size={0.75} />{/if}{item.pity}{item.at_least ? '+' : ''}</span>
  {/if}
</span>

<style>
  .item { display: inline-grid; justify-items: center; gap: var(--space-1); }
  .pity { display: inline-flex; align-items: center; gap: 0.125rem; font-size: var(--size-small); font-weight: 600; line-height: 1.25; }
</style>
