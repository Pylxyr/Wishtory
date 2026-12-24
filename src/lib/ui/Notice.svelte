<script lang="ts">
  import type { Snippet } from 'svelte';
  import { handOn } from './hand-on';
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
    /** A strip across the window: title and words run on in one line, and the buttons follow them. */
    strip?: boolean;
    /** What stands at the far edge, before the cross. */
    end?: Snippet;
  }
  let { kind = 'info', title, children, actions, onclose, strip = false, end }: Props = $props();
  const id = $props.id();
  /** Whether it appears in a place that is read out by itself, so that it must not be a second one inside. */
  let placed = $state(false);
</script>

<div class={['notice', 'cut', kind, { strip }]} role={placed ? 'group' : kind === 'error' ? 'alert' : 'status'} aria-labelledby={placed ? id : undefined} tabindex="-1" data-message
  {@attach (node) => { placed = node.parentElement?.closest('[aria-live]') != null; }} {@attach handOn}>
  <span class="mark"><Icon name={kind === 'ok' ? 'check' : kind === 'error' ? 'warning' : 'info'} /></span>
  <div class="content">
    {#if strip}<p class="words" {id}>{#if title}<b>{title}.</b>{' '}{/if}{@render children?.()}</p>
    {:else}<div class="words" {id}>{#if title}<b>{title}</b>{/if}{#if children}<div>{@render children()}</div>{/if}</div>{/if}
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
    {#if end}<div class="end">{@render end()}</div>{/if}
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

  .strip { font-size: var(--size-small); }
  .strip .words { flex: 0 1 auto; max-width: none; }
  .strip .actions { flex: none; margin-left: 0; }
  .end { margin-left: auto; }
</style>
