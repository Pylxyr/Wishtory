<script lang="ts">
  import { toasts } from '../state/toasts.svelte';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';

  const calm = $derived(toasts.list.filter((t) => t.kind !== 'error'));
  const errors = $derived(toasts.list.filter((t) => t.kind === 'error'));
</script>

<!-- Both boxes are always there: a screen reader only announces what is added to a live region it already knows. -->
<div class="toasts" role="region" aria-label="Messages" onpointerenter={() => toasts.hold()} onpointerleave={() => toasts.release()}
  onfocusin={() => toasts.hold()} onfocusout={() => toasts.release()}>
  {#each [{ list: calm, live: 'polite' }, { list: errors, live: 'assertive' }] as const as box (box.live)}
    <div class="box" aria-live={box.live}>
      {#each box.list as toast (toast.id)}
        <div class={['toast', toast.kind]}>
          <span class="mark"><Icon name={toast.kind === 'ok' ? 'check' : toast.kind === 'error' ? 'warning' : 'info'} /></span>
          <span class="text">{toast.text}</span>
          <IconButton icon="close" label="Close this message" onclick={() => toasts.close(toast.id)} />
        </div>
      {/each}
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; right: var(--space-5); bottom: var(--space-5); z-index: 50; width: min(420px, calc(100vw - 124px)); pointer-events: none; }
  .box { display: grid; gap: var(--space-2); }
  .box:last-child:not(:empty) { margin-top: var(--space-2); }
  .toast {
    display: flex; align-items: center; gap: var(--space-3); min-height: 48px; padding: 6px 8px 6px 16px; pointer-events: auto;
    border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--panel-2); box-shadow: 0 10px 30px #0005;
    animation: arrive var(--calm) var(--ease-out);
  }
  @keyframes arrive { from { opacity: 0; transform: translateY(12px); } }
  .mark { display: inline-flex; color: var(--accent); }
  .ok .mark { color: var(--ok); }
  .error { border-color: var(--err); }
  .error .mark { color: var(--err); }
  .text { flex: 1; min-width: 0; overflow-wrap: anywhere; }
</style>
