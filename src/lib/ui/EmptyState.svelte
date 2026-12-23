<script lang="ts">
  import type { Snippet } from 'svelte';
  interface Props {
    title: string;
    /** Why there is nothing, and what to do about it. */
    children?: Snippet;
    actions?: Snippet;
  }
  let { title, children, actions }: Props = $props();
</script>

<div class="empty">
  <h2>{title}</h2>
  {#if children}<div class="muted">{@render children()}</div>{/if}
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</div>

<style>
  .empty { display: grid; justify-items: start; gap: var(--space-3); max-width: 56ch; padding: var(--space-6) 0; }
  .actions { display: flex; flex-wrap: wrap; gap: var(--space-3); margin-top: var(--space-2); }
</style>
