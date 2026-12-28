<script lang="ts">
  import { groupDigits } from '../../lib/domain/format';
  import { Button } from '../../lib/ui';

  // A file with many accounts can produce thousands of remarks. Keep one page in the window.
  let { warnings }: { warnings: readonly string[] } = $props();
  const size = 10;
  let start = $state(0);
  const end = $derived(Math.min(start + size, warnings.length));
</script>

{#if warnings.length > size}
  <div class="pages small">
    <span class="digits" aria-live="polite" aria-atomic="true">Warnings {groupDigits(start + 1)}–{groupDigits(end)} of {groupDigits(warnings.length)}</span>
    <Button small aria-label="Previous warnings" disabled={!start} onclick={() => start -= size}>Previous</Button>
    <Button small aria-label="Next warnings" disabled={end === warnings.length} onclick={() => start += size}>Next</Button>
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
