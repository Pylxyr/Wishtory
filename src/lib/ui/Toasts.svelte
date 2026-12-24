<script lang="ts">
  import { copyErrorDetails } from '../state/report';
  import { toasts } from '../state/toasts.svelte';
  import { handOn } from './hand-on';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';

  const calm = $derived(toasts.list.filter((t) => t.kind !== 'error'));
  const errors = $derived(toasts.list.filter((t) => t.kind === 'error'));

  /** Shown in the top layer, and raised again with every message, so that an open dialog does not cover it. */
  function onTop(node: HTMLElement) {
    if (toasts.list.length === 0 && node.matches(':popover-open')) return;
    if (node.matches(':popover-open')) node.hidePopover();
    node.showPopover();
    node.scrollTop = node.scrollHeight; // the newest is the last one
  }
</script>

<!-- Both boxes are always there: a screen reader only announces what is added to a live region it already knows. -->
<div class="toasts" popover="manual" role="region" data-messages {@attach onTop} aria-label="Messages" onpointerenter={() => toasts.hold()} onpointerleave={() => toasts.release()}
  onfocusin={() => toasts.hold()} onfocusout={() => toasts.release()}>
  {#each [{ list: calm, live: 'polite' }, { list: errors, live: 'assertive' }] as const as box (box.live)}
    <div class="box" aria-live={box.live}>
      {#each box.list as toast (toast.id)}
        <div class={['toast', 'cut', toast.kind]} role="group" aria-labelledby="toast-{toast.id}" tabindex="-1" data-message {@attach handOn}>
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
  .toasts {
    --far: max(var(--space-5), (100vw - var(--wide)) / 2); /* in an ultrawide window, no further out than what is being looked at */
    /* The edge around it leaves room for the shadows, which a box that can scroll would cut off. */
    position: fixed; inset: auto calc(var(--far) - var(--space-5)) 0 auto; margin: 0; padding: var(--space-5); border: 0; width: min(26.25rem + 2 * var(--space-5), 100vw); max-height: 100vh;
    overflow: hidden auto; scrollbar-width: none; background: none; color: inherit; pointer-events: none;
  }
  .box { display: grid; gap: var(--space-2); }
  .box:last-child:not(:empty) { margin-top: var(--space-2); }
  .toast {
    display: flex; align-items: center; gap: var(--space-3); min-height: 3rem; padding: var(--space-1) var(--space-2) var(--space-1) var(--space-4); pointer-events: auto;
    --surface: var(--panel-2); --edge: var(--line); --cut: var(--cut-control); border-radius: var(--radius-control); box-shadow: var(--float);
    animation: arrive var(--calm) var(--ease-out);
  }
  @keyframes arrive { from { opacity: 0; transform: translateY(0.5rem); } }
  .mark { display: inline-flex; color: var(--accent); }
  .ok .mark { color: var(--ok); }
  .error { --edge: var(--err); }
  .error .mark { color: var(--err); }
  .text { flex: 1; min-width: 0; overflow-wrap: anywhere; }
</style>
