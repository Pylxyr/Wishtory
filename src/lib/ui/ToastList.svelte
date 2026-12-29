<script lang="ts">
  // The short messages of one place: the corner of the window, or a dialog.
  import { onDestroy, untrack } from 'svelte';
  import { toasts } from '../state/toasts.svelte';
  import Button from './Button.svelte';
  import CopyDetails from './CopyDetails.svelte';
  import { aimed, handOn } from './hand-on';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';
  import { opens } from './opens';
  import { roomFor } from './room';

  /** The dialog, or null for the corner. The box around this list is the one that scrolls. */
  let { place }: { place: object | null } = $props();
  const { calm, error, waiting } = $derived(toasts.standing(place));
  /** Whether the errors behind the one that stands are looked at as well. */
  let unfolded = $state(false);
  $effect(() => { if (!waiting.length) unfolded = false; });
  const errors = $derived(error ? [...(unfolded ? waiting : []), error] : []);

  let root: HTMLElement;
  let last = 0;
  const room = roomFor(() => (root ? [...root.querySelectorAll<HTMLElement>('[data-message]')] : []));
  $effect.pre(() => {
    void [calm, errors];
    room.before();
  });
  $effect(() => {
    const newest = Math.max(last, ...[...calm, ...errors].map((t) => t.id)), box = root.parentElement!;
    room.after(!place);
    if (newest > last) root.querySelector(`[data-message="${newest}"]`)?.scrollIntoView({ block: 'nearest' });
    else if (unfolded) box.scrollTop = box.scrollHeight; // the button that was pressed is in the last one
    last = newest;
  });

  const hold = () => toasts.hold(untrack(() => place));
  const letGo = () => toasts.release(untrack(() => place));
  /** Focus that shows no ring came by a click or by itself: nobody is reading there. */
  const read = (e: FocusEvent) => { if ((e.target as Element).matches(':focus-visible')) hold(); };
  /** Unless they are still being read: with the pointer on them, or by somebody who came with the keyboard. */
  function release(e: Event & { currentTarget: HTMLElement }) {
    if (!e.currentTarget.matches(':hover, :has(:focus-visible)')) letGo();
  }
  onDestroy(letGo);
</script>

<!-- Both boxes are always there: a screen reader only announces what is added to a live region it already knows. The errors that
     wait are read by whoever unfolds them, and not read out at once. -->
<div class="messages" data-messages role="presentation" bind:this={root} onpointerenter={hold} onpointerleave={release} onfocusin={read} onfocusout={release}>
  {#each [{ some: calm, live: 'polite' }, { some: errors, live: 'assertive' }] as const as box (box.live)}
    <div aria-live={box.live}>
      {#each box.some as toast (toast.id)}
        <div class={['toast', 'cut', 'opens', 'rises', toast.kind]} role="group" aria-labelledby="toast-{toast.id}" aria-live={waiting.includes(toast) ? 'off' : undefined} tabindex="-1"
          data-message={toast.id} {@attach handOn} transition:opens>
          <span class="mark"><Icon name={toast.kind === 'ok' ? 'check' : toast.kind === 'error' ? 'warning' : 'info'} /></span>
          <span class="text" id="toast-{toast.id}">{toast.text}</span>
          <span class="buttons">
            {#if toast.problem}<CopyDetails problem={toast.problem} />{/if}
            <IconButton icon="close" label="Close this message" onclick={(e) => { if (aimed(e)) toasts.close(toast.id); }} />
          </span>
          {#if toast === error && waiting.length}
            <Button class="more" small kind="quiet" icon="down" aria-expanded={unfolded} onclick={() => { unfolded = !unfolded; }}>{waiting.length} more<span class="visually-hidden"> {waiting.length === 1 ? 'error' : 'errors'}</span></Button>
          {/if}
        </div>
      {/each}
    </div>
  {/each}
</div>

<style>
  .messages { position: relative; isolation: isolate; margin-top: calc(-1 * var(--space-2)); }
  /* One line of words is as high as the buttons beside it, so that both stand on it, and so does the sign. */
  .toast {
    --line-room: calc((var(--control-height-small) - 1lh) / 2); --inner: calc((3rem - var(--control-height-small)) / 2);
    display: grid; grid-template-columns: max-content minmax(0, 1fr) max-content; align-items: start; column-gap: var(--space-3);
    min-height: 3rem; margin-top: var(--space-2); padding: var(--inner) var(--space-2) var(--inner) var(--space-4); pointer-events: auto;
    --surface: var(--panel-2); --edge: var(--line); --cut: var(--cut-control); border-radius: var(--radius-control); box-shadow: var(--shadow, none);
    --from-x: 100%; --from-y: 100%; /* the corner it comes out of */
  }
  .mark { display: inline-flex; align-items: center; height: 1lh; margin-top: var(--line-room); color: var(--accent); }
  .ok .mark { color: var(--ok); }
  .error { --edge: var(--err); }
  .error .mark { color: var(--err); }
  .text { padding-block: var(--line-room); overflow-wrap: anywhere; text-wrap: pretty; }
  .buttons { display: flex; gap: var(--space-3); }
  /* Below the words, and its own words on their edge. */
  .toast > :global(.more) { grid-column: 2 / -1; justify-self: start; margin-left: calc(-1 * var(--space-4)); }
  .toast > :global(.more[aria-expanded='true'] svg) { rotate: 180deg; }
</style>
