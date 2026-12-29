<script lang="ts">
  import type { Snippet } from 'svelte';
  import { aimed, handOn } from './hand-on';
  import Icon from './Icon.svelte';
  import IconButton from './IconButton.svelte';

  interface Props {
    kind?: 'info' | 'ok' | 'error';
    /** What has happened. */
    title?: string;
    /** What it means, or what to do about it. */
    children?: Snippet;
    /** Buttons that do something about it. */
    actions?: Snippet;
    /** Gives it a cross. */
    onclose?: () => void;
    /** A strip across the window: smaller, and the buttons follow the words instead of standing at its edge. */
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
  <div class="content">
    <div class="words" {id}>
      <span class="mark"><Icon name={kind === 'ok' ? 'check' : kind === 'error' ? 'warning' : 'info'} /></span>
      {#if title}<b>{title}</b>{/if}
      {#if children}<div>{@render children()}</div>{/if}
    </div>
    {#if actions || end}
      <div class="buttons">
        {#if actions}<div class="actions">{@render actions()}</div>{/if}
        {#if end}<div class="end">{@render end()}</div>{/if}
      </div>
    {/if}
  </div>
  {#if onclose}<IconButton icon="close" label="Close this message" onclick={(e) => { if (aimed(e)) onclose(); }} />{/if}
</div>

<style>
  .notice {
    --surface: var(--panel); --edge: var(--line); --cut: var(--cut-control);
    display: flex; align-items: center; gap: var(--space-3); min-width: 0; min-height: 3.5rem; padding: var(--space-2) var(--space-3) var(--space-2) var(--space-4);
    border-radius: var(--radius-control);
  }
  .mark { position: absolute; right: calc(100% + var(--space-3)); display: inline-flex; align-items: center; height: 1lh; color: var(--accent); } /* before the first line of the words */
  .ok .mark { color: var(--ok); }
  .error { --edge: var(--err); }
  .error .mark { color: var(--err); }
  /* The buttons stand at the far edge. Without room for that they go below the words and begin where those begin; the cross
     stays at the edge. */
  .content { flex: 1; min-width: 0; margin-left: calc(1.125rem + var(--space-3)); display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2) var(--space-3); }
  .words { position: relative; display: grid; flex: 999 1 20rem; min-width: 0; overflow-wrap: anywhere; text-wrap: pretty; }
  .words > :not(.mark) { max-width: var(--measure); }
  .buttons { display: flex; flex-wrap: wrap; gap: var(--space-2) var(--space-3); }
  .actions { display: flex; flex-wrap: wrap; gap: var(--space-2); }

  .strip { font-size: var(--size-small); line-height: 1.4; } /* two lines and the least height of a button take the same room */
  .strip .words { max-width: var(--measure); }
  .strip .buttons { flex: 1 1 auto; }
  .end { margin-left: auto; }
</style>
