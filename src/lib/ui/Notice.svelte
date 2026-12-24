<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';

  interface Props {
    kind?: 'info' | 'ok' | 'error';
    title?: string;
    children?: Snippet;
    /** Buttons that do something about it. */
    actions?: Snippet;
    /** Gives it a cross. */
    onclose?: () => void;
  }
  let { kind = 'info', title, children, actions, onclose }: Props = $props();
</script>

<div class={['notice', 'cut', kind]} role={kind === 'error' ? 'alert' : 'status'}>
  <span class="mark"><Icon name={kind === 'ok' ? 'check' : kind === 'error' ? 'warning' : 'info'} /></span>
  <div class="content">
    <div class="words">{#if title}<b>{title}</b>{/if}{#if children}<div>{@render children()}</div>{/if}</div>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
  {#if onclose}<IconButton icon="close" label="Close this message" onclick={onclose} />{/if}
</div>

<style>
  .notice {
    --surface: var(--panel); --edge: var(--line); --cut: var(--cut-control);
    display: flex; align-items: center; gap: var(--space-3); min-height: 3.5rem; padding: var(--space-2) var(--space-3) var(--space-2) var(--space-4);
    border-radius: var(--radius-control);
  }
  .mark { display: inline-flex; color: var(--accent); }
  .ok .mark { color: var(--ok); }
  .error { --edge: var(--err); }
  .error .mark { color: var(--err); }
  /* Without room for both, the buttons go below the words; the cross stays at the edge. */
  .content { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2) var(--space-3); }
  .words { flex: 1 1 16ch; min-width: 0; max-width: var(--measure); overflow-wrap: anywhere; text-wrap: pretty; }
  .actions { display: flex; flex-wrap: wrap; margin-left: auto; gap: var(--space-2); }
</style>
