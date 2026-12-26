<script lang="ts">
  // "Copy error details", for a problem that a message cannot say what to do about. How that went stands on the button itself for a
  // moment: a message of its own would take the place of the one somebody is reading.
  import { onDestroy } from 'svelte';
  import { copyErrorDetails } from '../state/report';
  import Button from './Button.svelte';
  import IconButton from './IconButton.svelte';

  interface Props {
    /** The caught value. */
    problem: unknown;
    /** With its words on it, for an empty page. In a message only its sign has room. */
    words?: boolean;
  }
  let { problem, words = false }: Props = $props();

  const LABEL = 'Copy error details', STAYS_MS = 3000;
  let went = $state.raw<{ says: string; icon: 'check' | 'warning' } | null>(null);
  let timer: ReturnType<typeof setTimeout>;
  onDestroy(() => clearTimeout(timer));
  async function copy() {
    const copied = await copyErrorDetails(problem);
    look();
    went = copied ? { says: 'Copied', icon: 'check' } : { says: 'Not copied. Try again.', icon: 'warning' };
    clearTimeout(timer);
    timer = setTimeout(() => { went = null; }, STAYS_MS);
  }

  let said: HTMLElement;
  /** Whether it stands in a place that is read out by itself, so that it must not be a second one inside. */
  let placed = $state(false);
  function look() {
    const place = said.parentElement!.closest('[aria-live], [role=alert], [role=status]');
    placed = place !== null && place.ariaLive !== 'off';
  }
  $effect(look);
</script>

{#if words}
  <Button kind="quiet" icon={went?.icon ?? 'copy'} aria-label={LABEL} onclick={copy}><span class="both"><span class={{ unseen: went }}>{LABEL}</span>{#if went}<span>{went.says}</span>{/if}</span></Button>
{:else}
  <IconButton icon={went?.icon ?? 'copy'} label={LABEL} says={went?.says} onclick={copy} />
{/if}
<span class="visually-hidden" role={placed ? undefined : 'status'} bind:this={said}>{went?.says}</span>

<style>
  .both { display: grid; } /* the longer words keep the width */
  .both > * { grid-area: 1 / 1; }
  .unseen { visibility: hidden; }
</style>
