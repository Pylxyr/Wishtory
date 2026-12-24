<script lang="ts">
  import type { Snippet } from 'svelte';
  interface Props {
    title: string;
    /** Why there is nothing, and what to do about it. */
    children?: Snippet;
    actions?: Snippet;
    /** 1 where it is all there is in the window, so that the title is its heading. */
    level?: 1 | 2;
  }
  let { title, children, actions, level = 2 }: Props = $props();
</script>

<div class="empty">
  <svelte:element this={`h${level}`}>{title}</svelte:element>
  {#if children}<div class="muted">{@render children()}</div>{/if}
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</div>

<style>
  /* In the middle of its place as a block; its lines begin at one edge, so that a longer text can be read. */
  .empty { display: grid; gap: var(--space-3); width: fit-content; max-width: var(--measure); margin: auto; padding: var(--space-6) 0; overflow-wrap: anywhere; text-wrap: pretty; }
  h1, h2 { font-size: var(--size-h2); }
  .actions { display: flex; flex-wrap: wrap; gap: var(--space-3); margin-top: var(--space-2); }
</style>
