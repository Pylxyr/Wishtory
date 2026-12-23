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

<div class={['notice', kind]} role={kind === 'error' ? 'alert' : 'status'}>
  <span class="mark"><Icon name={kind === 'ok' ? 'check' : kind === 'error' ? 'warning' : 'info'} /></span>
  <div class="words">{#if title}<b>{title}</b>{/if}{#if children}<div>{@render children()}</div>{/if}</div>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
  {#if onclose}<IconButton icon="close" label="Close" onclick={onclose} />{/if}
</div>

<style>
  .notice {
    display: flex; align-items: center; gap: var(--space-3); min-height: 52px; padding: 8px var(--space-3) 8px var(--space-4);
    background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius-control);
  }
  .mark { display: inline-flex; color: var(--accent); }
  .ok .mark { color: var(--ok); }
  .error { border-color: var(--err); }
  .error .mark { color: var(--err); }
  .words { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  b { font-weight: 600; }
  .actions { display: flex; flex-wrap: wrap; gap: var(--space-2); }
</style>
