<script lang="ts">
  // A sentence of the game that is open, with every rank in it whole: "S-Rank" would break at its hyphen.
  import { session } from '../state/session.svelte';

  let { text }: { text: string } = $props();
  const { r5, r4, r3 } = $derived(session.info);
  /** Every second one is a rank. */
  const parts = $derived(text.split(new RegExp(`(${r5}|${r4}|${r3})`)));
</script>

{#each parts as part, i (i)}{#if i % 2}<span>{part}</span>{:else}{part}{/if}{/each}

<style>
  span { white-space: nowrap; }
</style>
