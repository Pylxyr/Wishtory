<script lang="ts">
  import type { Snippet } from 'svelte';
  interface Props {
    title?: string;
    /** Small controls at the right of the title. */
    actions?: Snippet;
    children: Snippet;
    /** Leaves out the padding, for a list or table that reaches the edges. */
    flush?: boolean;
    class?: string;
  }
  let { title, actions, children, flush = false, class: extra }: Props = $props();
  const id = $props.id();
</script>

<section class={['panel', 'cut', { flush }, extra]} aria-labelledby={title ? id : undefined}>
  {#if title}<header><h2 {id}>{title}</h2>{@render actions?.()}</header>{/if}
  {@render children()}
</section>

<style>
  .panel { --surface: var(--panel); --edge: var(--line); --cut: var(--cut-panel); min-width: 0; padding: var(--space-5); border-radius: var(--radius); }
  .flush { padding: var(--stroke); overflow: hidden; clip-path: var(--shape); }
  header { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-3); margin-bottom: var(--space-4); }
  .flush > header { margin: 0; padding: var(--space-4) var(--space-5); }
  h2 { flex: 1; font-size: var(--size-h3); }
</style>
