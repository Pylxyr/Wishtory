<script lang="ts">
  import type { Gap } from '../../lib/backend/types.gen';
  import { gapSentence } from '../../lib/domain/time';
  import { clock } from '../../lib/state';
  import { gapAnswers } from '../../lib/state/gaps.svelte';
  import { Button, GapQuestion } from '../../lib/ui';

  let { gap }: { gap: Gap } = $props();
  const answers = gapAnswers(), id = $props.id();
  let place = $state.raw<HTMLElement>();
</script>

<div class="question small" bind:this={place}>
  {#if gap.missing === null}<GapQuestion {gap} {answers} {place} />
  {:else}
    <p {id}>{gapSentence(gap, clock.now)}</p>
    <span role="group" aria-labelledby={id}><Button small busy={answers.saying?.answer === null} onclick={() => answers.say(gap, null, place)}>Take it back</Button></span>
  {/if}
</div>

<style>
  .question { display: flex; flex-wrap: wrap; gap: var(--space-1) var(--space-4); align-items: center; align-content: center;
    height: 100%; padding: 0 var(--space-3); line-height: 1.35; }
</style>
