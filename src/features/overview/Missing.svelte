<script lang="ts">
  // What is missing under the counter of a pool, and what closes it. Where only the person can know whether there were pulls, it asks
  // them. It asks once, for every pool of the account, and the answer is taken back where it was given.
  import { session } from '../../lib/state';
  import { gapAnswers } from '../../lib/state/gaps.svelte';
  import { Button } from '../../lib/ui';
  import type { MissingPulls } from './words';

  interface Props {
    missing: MissingPulls;
    /** On a stage that stands aside it is only told: the chosen one asks. */
    aside: boolean;
  }
  let { missing, aside }: Props = $props();
  const id = $props.id();
  let place = $state.raw<HTMLElement>();
  const answers = gapAnswers();
</script>

{#if aside}<p class="muted small">{missing.asked?.text ?? missing.told[0]?.text}</p>
{:else}
  <div class="missing small" bind:this={place}>
    {#if missing.asked}
      {const asked = $derived(missing.asked)}
      <p id="{id}-question">{asked.question}</p>
      <div class="answers" role="group" aria-labelledby="{id}-question">
        <Button small busy={answers.saying?.answer === 'nothing'} onclick={() => answers.say(asked.gap, 'nothing', place)}>I made no pulls in that time</Button>
        <Button small kind="quiet" busy={answers.saying?.answer === 'something'} onclick={() => answers.say(asked.gap, 'something', place)}>I did</Button>
      </div>
    {/if}
    <!-- Keyed by the time, so that a button never comes to stand for another one. -->
    {#each missing.told as { text, gap, importHelps }, i (gap?.to ?? '')}
      <p class="muted"><span id="{id}-{i}">{text}</span>
        <span class="ways">
          {#if importHelps}<button type="button" class="link" onclick={() => session.openPage('transfer')}>Import a file</button>{/if}
          {#if gap}<button type="button" class="link" aria-describedby="{id}-{i}" onclick={() => answers.say(gap, null, place)}>Take it back</button>{/if}
        </span></p>
    {/each}
  </div>
{/if}

<style>
  .missing { display: grid; gap: var(--space-2); }
  .answers { display: flex; flex-wrap: wrap; gap: var(--space-1); }
  .answers :global(button) { --side: var(--space-3); } /* both on one line beside the smallest art */
  .ways { display: inline-flex; flex-wrap: wrap; gap: 0 var(--space-3); } /* two ways on, not one long link */
  .link { display: inline; font-size: inherit; font-weight: 500; color: var(--text); text-decoration: underline; text-underline-offset: 0.2em; }
</style>
