<script lang="ts">
  // The short messages of one place: the corner of the window, or a dialog.
  import { onDestroy } from 'svelte';
  import { copyErrorDetails } from '../state/report';
  import { toasts, type Toast } from '../state/toasts.svelte';
  import { handOn } from './hand-on';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';
  import { opens } from './opens';

  let { list }: { list: readonly Toast[] } = $props();
  const calm = $derived(list.filter((t) => t.kind !== 'error'));
  const errors = $derived(list.filter((t) => t.kind === 'error'));

  const hold = () => toasts.hold();
  /** Focus that shows no ring came by a click or by itself: nobody is reading there. */
  const read = (e: FocusEvent) => { if ((e.target as Element).matches(':focus-visible')) hold(); };
  /** Unless they are still being read: with the pointer on them, or by somebody who came with the keyboard. */
  function release(e: Event & { currentTarget: HTMLElement }) {
    if (!e.currentTarget.matches(':hover, :has(:focus-visible)')) toasts.release();
  }
  onDestroy(() => toasts.release());
</script>

<!-- Both boxes are always there: a screen reader only announces what is added to a live region it already knows. -->
<div data-messages role="presentation" onpointerenter={hold} onpointerleave={release} onfocusin={read} onfocusout={release}>
  {#each [{ some: calm, live: 'polite' }, { some: errors, live: 'assertive' }] as const as box (box.live)}
    <div class="box" aria-live={box.live}>
      {#each box.some as toast (toast.id)}
        <div class={['toast', 'cut', 'opens', 'rises', toast.kind]} role="group" aria-labelledby="toast-{toast.id}" tabindex="-1" data-message {@attach handOn} transition:opens>
          <span class="mark"><Icon name={toast.kind === 'ok' ? 'check' : toast.kind === 'error' ? 'warning' : 'info'} /></span>
          <span class="text" id="toast-{toast.id}">{toast.text}</span>
          {#if toast.problem}<IconButton icon="copy" label="Copy error details" onclick={() => copyErrorDetails(toast.problem)} />{/if}
          <IconButton icon="close" label="Close this message" onclick={() => toasts.close(toast.id)} />
        </div>
      {/each}
    </div>
  {/each}
</div>

<style>
  .box { display: grid; gap: var(--space-2); }
  .box:not(:empty) + .box:not(:empty) { margin-top: var(--space-2); }
  /* One line of words is as high as the buttons beside it, so that both stand on it, and so does the sign. */
  .toast {
    --line-room: calc((var(--control-height-small) - 1lh) / 2);
    display: flex; align-items: start; gap: var(--space-3); min-height: 3rem; padding: calc((3rem - var(--control-height-small)) / 2) var(--space-2) calc((3rem - var(--control-height-small)) / 2) var(--space-4); pointer-events: auto;
    --surface: var(--panel-2); --edge: var(--line); --cut: var(--cut-control); border-radius: var(--radius-control); box-shadow: var(--shadow, none);
    --from-x: 100%; --from-y: 100%; /* the corner it comes out of */
  }
  .mark { display: inline-flex; align-items: center; height: 1lh; margin-top: var(--line-room); color: var(--accent); }
  .ok .mark { color: var(--ok); }
  .error { --edge: var(--err); }
  .error .mark { color: var(--err); }
  .text { flex: 1; min-width: 0; padding-block: var(--line-room); overflow-wrap: anywhere; text-wrap: pretty; }
</style>
