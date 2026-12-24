<script module lang="ts">
  import type { Snippet } from 'svelte';
  /** Leaves out a fact whose value is null, so a page can list what it may not know. */
  export interface Fact { name: string; value: string | Snippet | null }
</script>

<script lang="ts">
  // Names and values, such as the version and date of the app. A value can be a snippet, for a link or a button.
  let { facts }: { facts: readonly Fact[] } = $props();
</script>

<dl>
  {#each facts as { name, value } (name)}
    {#if value !== null}<div><dt>{name}</dt><dd>{#if typeof value === 'string'}{value}{:else}{@render value()}{/if}</dd></div>{/if}
  {/each}
</dl>

<style>
  dl { container-type: inline-size; }
  div { display: grid; grid-template-columns: clamp(7rem, 35%, 14rem) 1fr; gap: 0 var(--space-4); align-items: baseline; padding: var(--space-2) 0; }
  div + div { border-top: 1px solid var(--line); }
  dt { color: var(--muted); }
  dd { min-width: 0; font-weight: 500; overflow-wrap: anywhere; }
  @container (width < 16rem) { div { grid-template-columns: 1fr; } }
</style>
