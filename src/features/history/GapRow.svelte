<script lang="ts">
  import type { Gap } from '../../lib/backend/types.gen';
  import { gapWords } from '../../lib/domain/time';
  import { clock } from '../../lib/state';
  import { gapAnswers } from '../../lib/state/gaps.svelte';
  import { Button } from '../../lib/ui';

  let { gap }: { gap: Gap } = $props();
  const answers = gapAnswers(), id = $props.id();
  const when = $derived(gapWords(gap, clock.now));
  let place = $state.raw<HTMLElement>();
</script>

<div class="question small" role="group" aria-labelledby={id} bind:this={place}>
  {#if gap.missing === null}
    <span {id}>Did you make any pulls {when} that are missing here?</span>
    <span class="answers">
      <Button small busy={answers.saying?.answer === 'nothing'} onclick={() => answers.say(gap, 'nothing', place)}>
        I made no pulls in that time
      </Button>
      <Button small kind="quiet" busy={answers.saying?.answer === 'something'} onclick={() => answers.say(gap, 'something', place)}>
        I did
      </Button>
    </span>
  {:else}
    <span {id}>{gap.missing === 'nothing' ? `You said you made no pulls ${when}.` : `Pulls ${when} are missing.`}</span>
    <Button small busy={answers.saying?.answer === null} onclick={() => answers.say(gap, null, place)}>Take it back</Button>
  {/if}
</div>

<style>
  .question { display: flex; flex-wrap: wrap; gap: 0 var(--space-2); align-items: center; align-content: center;
    height: 100%; padding: 0 var(--space-3); line-height: 1.35; }
  .answers { display: flex; }
  .question :global(button) { --side: var(--space-3); }
</style>
