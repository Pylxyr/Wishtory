<script lang="ts">
  // The sentence about the next 5★ of a pool: "Next 5★ is guaranteed", "Next 5★ is a 50/50", or that it is not known yet,
  // with the reason for whoever asks. Nothing for a pool in which nothing is featured.
  import type { PoolPity } from '../backend/types.gen';
  import { guaranteeWords } from '../domain/outcome';
  import { session } from '../state/session.svelte';
  import Explain from './Explain.svelte';
  import Ranked from './Ranked.svelte';

  let { pool }: { pool: PoolPity } = $props();
  const words = $derived(guaranteeWords(session.game, pool));
</script>

{#if words}<span class="guarantee"><Ranked text={words.sentence} /></span>{#if words.why}{' '}<Explain><Ranked text={words.why} /></Explain>{/if}{/if}

<style>
  .guarantee { font-weight: 600; }
</style>
