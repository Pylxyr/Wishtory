<script lang="ts">
  // What a 5★ was: "Won 50/50", "Lost 75/25", "Guaranteed", "Not known yet". Nothing where nothing was at stake.
  import type { PullOutcome } from '../backend/types.gen';
  import { outcomeWords } from '../domain/outcome';
  import Icon from './Icon.svelte';

  interface Props {
    outcome: PullOutcome | null;
    /** `featured_odds` of the pool it came from. */
    odds: number | null;
  }
  let { outcome, odds }: Props = $props();
  const words = $derived(outcomeWords(outcome, odds));
</script>

{#if words}<span class={['outcome', words.tone]}><Icon name={words.mark} size={0.875} />{words.text}</span>{/if}

<style>
  .outcome { display: inline-flex; align-items: center; gap: var(--space-1); white-space: nowrap; font-weight: 500; }
</style>
