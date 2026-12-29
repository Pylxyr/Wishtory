<script lang="ts">
  import { tick } from 'svelte';
  import { groupDigits } from '../../lib/domain/format';
  import { Button } from '../../lib/ui';

  // A file with many accounts can produce thousands of remarks. Keep one page in the window.
  let { warnings }: { warnings: readonly string[] } = $props();
  const size = 10;
  let start = $state(0);
  const end = $derived(Math.min(start + size, warnings.length));

  async function turn(button: HTMLButtonElement, by: number) {
    const focused = button === document.activeElement;
    start += by;
    // At either end the pressed button becomes disabled. Wait until its neighbour is enabled.
    await tick();
    if (focused && button.disabled) button.parentElement?.querySelector<HTMLButtonElement>('button:enabled')?.focus();
  }
</script>

{#if warnings.length > size}
  <div class="pages small">
    <span class="digits" aria-live="polite" aria-atomic="true">Warnings {groupDigits(start + 1)}–{groupDigits(end)} of {groupDigits(warnings.length)}</span>
    <Button small aria-label="Previous warnings" disabled={!start} onclick={e => turn(e.currentTarget, -size)}>Previous</Button>
    <Button small aria-label="Next warnings" disabled={end === warnings.length} onclick={e => turn(e.currentTarget, size)}>Next</Button>
  </div>
{/if}
<ul class="small">
  {#each warnings.slice(start, end) as warning, i (i)}<li dir="auto">{warning}</li>{/each}
</ul>

<style>
  .pages { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); margin-top: var(--space-3); }
  ul, li + li { margin-top: var(--space-2); }
  li { overflow-wrap: anywhere; }
</style>
