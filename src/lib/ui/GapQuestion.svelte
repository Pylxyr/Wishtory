<script lang="ts">
  // What only the person can know: whether they pulled in a time from which nothing is saved. The same question on every page.
  import type { Gap } from '../backend/types.gen';
  import { gapSentence } from '../domain/time';
  import { clock } from '../state/clock.svelte';
  import type { gapAnswers } from '../state/gaps.svelte';
  import Button from './Button.svelte';

  interface Props {
    gap: Gap;
    answers: Pick<ReturnType<typeof gapAnswers>, 'saying' | 'say'>;
    /** The box around all that is said about this time: when an answer takes the pressed button away, focus goes on in it. */
    place: HTMLElement | undefined;
  }
  let { gap, answers, place }: Props = $props();
  const id = $props.id();
</script>

<p {id}>{gapSentence(gap, clock.now)}</p>
<div class="answers" role="group" aria-labelledby={id}>
  <Button small busy={answers.saying?.answer === 'nothing'} onclick={() => answers.say(gap, 'nothing', place)}>I made no pulls in that time</Button>
  <Button small kind="quiet" busy={answers.saying?.answer === 'something'} onclick={() => answers.say(gap, 'something', place)}>I did</Button>
</div>

<style>
  /* `pre-line` breaks it at one place whatever its dates are, so that it takes as much room on every day. */
  p { white-space: var(--question, normal); }
  .answers { display: flex; flex-wrap: wrap; gap: var(--space-1); }
  .answers :global(button) { --side: var(--space-3); }
</style>
